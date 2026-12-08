use std::collections::{BTreeMap, BTreeSet};

use super::{Change, ChangeSet, Journal, LoadError, LogGrowth, SchemaDescription, Snapshot};
use crate::{
    Fault, FaultKind, Flow, Key, Origin, Ref, Relations, TraceId,
    wire::{BadInput, WireCx},
};

type Read = Box<dyn Fn(&Flow, &WireCx, &Selection, &mut Vec<Change>) -> Result<(), BadInput>>;
type Write = Box<dyn Fn(&mut Flow, &WireCx, Change) -> Result<(), BadInput>>;

pub(crate) struct Storage {
    name: String,
    owned: Option<(Origin, usize)>,
    read: Read,
    write: Write,
    pub(crate) new_requirement: Option<(Relations, Key)>,
}

pub(crate) enum Selection {
    All,
    Written(BTreeMap<usize, BTreeSet<Option<Ref>>>),
}

impl Selection {
    pub(crate) fn selected(&self, slot: usize) -> bool {
        match self {
            Self::All => true,
            Self::Written(slots) => slots.contains_key(&slot),
        }
    }

    pub(crate) fn rows(&self, slot: usize) -> impl Iterator<Item = Ref> + '_ {
        match self {
            Self::All => None,
            Self::Written(slots) => slots.get(&slot),
        }
        .into_iter()
        .flatten()
        .filter_map(|id| *id)
    }
}

impl Storage {
    pub(crate) fn new(
        name: &str,
        owned: Option<(Origin, usize)>,
        read: impl Fn(&Flow, &WireCx, &Selection, &mut Vec<Change>) -> Result<(), BadInput> + 'static,
        write: impl Fn(&mut Flow, &WireCx, Change) -> Result<(), BadInput> + 'static,
    ) -> Self {
        // Each registration owns a single declaration's codecs and slot handles.
        Self {
            name: name.into(),
            owned,
            read: Box::new(move |flow, wire, selection, out| read(flow, wire, selection, out)),
            write: Box::new(write),
            new_requirement: None,
        }
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    fn collect(
        &self,
        flow: &Flow,
        wire: &WireCx,
        selection: &Selection,
        out: &mut Vec<Change>,
        counters: Option<&BTreeMap<usize, u64>>,
    ) -> Result<(), BadInput> {
        if let Some((origin, _)) = self.owned
            && selection.selected(origin.counter.index)
        {
            let last = counters
                .and_then(|saved| saved.get(&origin.counter.index).copied())
                .or_else(|| flow.slot(origin.counter).copied())
                .ok_or(BadInput::InvalidIdentity)?;
            out.push(Change::Counter {
                block: self.name.clone(),
                last,
            });
        }
        (self.read)(flow, wire, selection, out)
    }

    pub(super) fn apply(
        &self,
        flow: &mut Flow,
        wire: &WireCx,
        change: Change,
    ) -> Result<(), BadInput> {
        if let Change::Counter { last, .. } = change {
            let (origin, _) = self.owned.ok_or(BadInput::Expected("an allocating set"))?;
            *flow
                .slot_mut(origin.counter)
                .ok_or(BadInput::InvalidIdentity)? = last;
            Ok(())
        } else {
            (self.write)(flow, wire, change)
        }
    }
}

pub(crate) struct Persistence {
    pub(crate) wire: WireCx,
    schema: SchemaDescription,
    journal: Box<dyn Journal>,
    counters: BTreeMap<usize, u64>,
    next_trace: Option<u64>,
    startup: Startup,
}

enum Startup {
    Create,
    Checkpoint,
    Existing,
}

impl Persistence {
    pub(crate) fn open(
        journal: Box<dyn Journal>,
        wire: WireCx,
        schema: SchemaDescription,
        previous: Option<(TraceId, bool)>,
        storage: &[Storage],
        flow: &Flow,
    ) -> Self {
        let startup = match previous {
            None => Startup::Create,
            Some((_, true)) => Startup::Checkpoint,
            Some(_) => Startup::Existing,
        };
        let counters = storage
            .iter()
            .filter_map(|entry| {
                let (origin, _) = entry.owned?;
                Some((origin.counter.index, *flow.slot(origin.counter)?))
            })
            .collect();
        Self {
            wire: wire.for_persistence(),
            schema,
            journal,
            counters,
            next_trace: previous.map_or(Some(0), |(trace, _)| trace.0.checked_add(1)),
            startup,
        }
    }

    pub(crate) fn commit(
        &mut self,
        storage: &[Storage],
        flow: &Flow,
        request: &str,
    ) -> Result<(), Fault> {
        let startup = std::mem::replace(&mut self.startup, Startup::Existing);
        let selection = if matches!(startup, Startup::Create) {
            Selection::All
        } else {
            let mut slots = flow.journal.written();
            for &slot in flow.allocations.iter().flatten() {
                slots.entry(slot).or_default();
            }
            for entry in storage {
                if let Some((origin, rows)) = entry.owned
                    && let Some(&durable) = self.counters.get(&origin.counter.index)
                    && slots
                        .get(&rows)
                        .is_some_and(|ids| ids.iter().flatten().any(|id| id.number > durable))
                {
                    slots.entry(origin.counter.index).or_default();
                }
            }
            Selection::Written(slots)
        };
        let changes = collect(storage, flow, &mut self.wire, &selection, None)
            .map_err(|error| Fault::persistence(FaultKind::Journal, error))?;
        if changes.state.is_empty() && matches!(startup, Startup::Existing) {
            return Ok(());
        }
        let checkpoint = if matches!(startup, Startup::Checkpoint) {
            Some(
                collect(storage, flow, &mut self.wire, &Selection::All, None)
                    .map_err(|error| Fault::persistence(FaultKind::Journal, error))?,
            )
        } else {
            None
        };
        let trace = self
            .next_trace
            .ok_or_else(|| Fault::persistence(FaultKind::Journal, LoadError::TraceExhausted))?;
        let commit = ChangeSet {
            request: request.into(),
            now: flow.now().0,
            trace: TraceId(trace),
            changes: changes.state,
        };
        self.journal
            .append(&self.schema, &commit, checkpoint.as_ref())
            .map_err(|error| Fault::persistence(FaultKind::Journal, LoadError::Journal(error)))?;
        self.next_trace = trace.checked_add(1);
        for entry in storage {
            if let Some((origin, _)) = entry.owned
                && (selection.selected(origin.counter.index) || checkpoint.is_some())
                && let Some(&last) = flow.slot(origin.counter)
            {
                self.counters.insert(origin.counter.index, last);
            }
        }
        Ok(())
    }

    pub(crate) fn log_growth(&self) -> Option<LogGrowth> {
        self.journal.log_growth()
    }

    pub(crate) fn checkpoint(&mut self, storage: &[Storage], flow: &Flow) -> Result<(), Fault> {
        let snapshot = self
            .snapshot(storage, flow)
            .map_err(|error| Fault::persistence(FaultKind::Journal, error))?;
        self.journal
            .checkpoint(&snapshot)
            .map_err(|error| Fault::persistence(FaultKind::Journal, LoadError::Journal(error)))
    }

    pub(crate) fn snapshot(&self, storage: &[Storage], flow: &Flow) -> Result<Snapshot, LoadError> {
        collect(
            storage,
            flow,
            &mut self.wire.clone(),
            &Selection::All,
            Some(&self.counters),
        )
    }
}

pub(crate) fn collect(
    storage: &[Storage],
    flow: &Flow,
    wire: &mut WireCx,
    selection: &Selection,
    counters: Option<&BTreeMap<usize, u64>>,
) -> Result<Snapshot, LoadError> {
    wire.invalid_encoding();
    let mut state = Vec::new();
    for entry in storage {
        wire.stored_scope(&entry.name);
        entry
            .collect(flow, wire, selection, &mut state, counters)
            .map_err(|error| state_error(&entry.name, error.to_string()))?;
        if wire.invalid_encoding() {
            return Err(state_error(
                &entry.name,
                BadInput::InvalidIdentity.to_string(),
            ));
        }
    }
    Ok(Snapshot { state })
}

pub(super) fn state_error(block: &str, detail: impl Into<String>) -> LoadError {
    LoadError::State {
        block: block.into(),
        detail: detail.into(),
    }
}
