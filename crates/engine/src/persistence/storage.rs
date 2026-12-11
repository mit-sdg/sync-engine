use std::{
    collections::BTreeMap,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

use super::{
    Change, ChangeSet, Journal, JournalError, LoadError, LogGrowth, SchemaDescription, Snapshot,
    state::verify_parameter_origin,
};
use crate::{
    Fault, FaultKind, Flow, Key, Origin, Relations, TraceId,
    application::PENDING_AFTER,
    savepoint::SlotWrites,
    serving::CommitSequences,
    wire::{BadInput, Value, WireCx},
};

type Read =
    Box<dyn Fn(&Flow, &WireCx, &Selection, &mut Vec<Change>) -> Result<(), BadInput> + Send + Sync>;
type TableIsEmpty = Box<dyn Fn(&Flow) -> bool + Send + Sync>;
type Write = Box<dyn Fn(&mut Flow<'static>, &WireCx, Change) -> Result<(), BadInput> + Send + Sync>;

pub(crate) struct Storage {
    name: String,
    slot: usize,
    order: Option<usize>,
    owned: Option<Origin>,
    read: Read,
    write: Write,
    table_is_empty: Option<TableIsEmpty>,
    pub(crate) new_requirement: Option<(Relations, Key)>,
}

pub(crate) enum Selection {
    All,
    Create,
    Written(BTreeMap<usize, SlotWrites>),
}

impl Selection {
    pub(crate) fn selected(&self, slot: usize) -> bool {
        match self {
            Self::All | Self::Create => true,
            Self::Written(slots) => slots.contains_key(&slot),
        }
    }

    pub(crate) fn writes(&self, slot: usize) -> Option<&SlotWrites> {
        match self {
            Self::All | Self::Create => None,
            Self::Written(slots) => slots.get(&slot),
        }
    }
}

impl Storage {
    pub(crate) fn new(
        name: &str,
        slot: usize,
        owned: Option<Origin>,
        read: impl Fn(&Flow, &WireCx, &Selection, &mut Vec<Change>) -> Result<(), BadInput>
        + Send
        + Sync
        + 'static,
        write: impl Fn(&mut Flow<'static>, &WireCx, Change) -> Result<(), BadInput>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        // Each registration owns a single declaration's codecs and slot handles.
        Self {
            name: name.into(),
            slot,
            order: None,
            owned,
            read: Box::new(move |flow, wire, selection, out| read(flow, wire, selection, out)),
            write: Box::new(write),
            table_is_empty: None,
            new_requirement: None,
        }
    }

    pub(crate) fn with_table(
        mut self,
        order: Option<usize>,
        is_empty: impl Fn(&Flow) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.order = order;
        self.table_is_empty = Some(Box::new(is_empty));
        self
    }

    pub(super) fn stores_table(&self) -> bool {
        self.table_is_empty.is_some()
    }

    pub(crate) fn slots(&self) -> impl Iterator<Item = usize> {
        std::iter::once(self.slot).chain(self.order)
    }

    pub(super) fn check_restore_target(&self, flow: &Flow) -> Result<(), LoadError> {
        if self
            .table_is_empty
            .as_ref()
            .is_some_and(|is_empty| !is_empty(flow))
        {
            return Err(state_error(
                &self.name,
                "Cannot restore into a populated table",
            ));
        }
        Ok(())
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
    ) -> Result<(), BadInput> {
        if let Some(origin) = self.owned
            && selection.selected(origin.counter.index)
        {
            let last = flow
                .slot(origin.counter)
                .copied()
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
        flow: &mut Flow<'static>,
        wire: &WireCx,
        change: Change,
    ) -> Result<(), BadInput> {
        if let Change::Counter { last, .. } = change {
            let origin = self.owned.ok_or(BadInput::Expected("an allocating set"))?;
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
    journal: Mutex<Box<dyn Journal>>,
    pub(crate) store_id: [u8; 16],
    counters: BTreeMap<usize, u64>,
    next_trace: Option<u64>,
    committed: u64,
    durable: AtomicU64,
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
        wire: &WireCx,
        schema: SchemaDescription,
        previous: Option<(u64, TraceId, bool)>,
        storage: &[Storage],
        flow: &Flow,
    ) -> Result<Self, LoadError> {
        let startup = match previous {
            None => Startup::Create,
            Some((_, _, true)) => Startup::Checkpoint,
            Some(_) => Startup::Existing,
        };
        let counters = storage
            .iter()
            .filter_map(|entry| {
                let origin = entry.owned?;
                Some((origin.counter.index, *flow.slot(origin.counter)?))
            })
            .collect();
        let sequence = previous.map_or(0, |(sequence, _, _)| sequence);
        Ok(Self {
            wire: stored_wire(storage, wire),
            schema,
            store_id: journal.store_id().map_err(LoadError::Journal)?,
            journal: Mutex::new(journal),
            counters,
            next_trace: previous.map_or(Some(0), |(_, trace, _)| trace.0.checked_add(1)),
            committed: sequence,
            durable: AtomicU64::new(sequence),
            startup,
        })
    }

    pub(crate) fn commit(
        &mut self,
        storage: &[Storage],
        flow: &Flow,
        request: &str,
        watched: &mut [(&'static str, u64)],
    ) -> Result<(), Fault> {
        let startup = &self.startup;
        let selection = if matches!(startup, Startup::Create) {
            Selection::Create
        } else {
            let mut slots = flow.journal.written();
            for origin in storage.iter().filter_map(|entry| entry.owned) {
                let slot = origin.counter.index;
                if flow.slot(origin.counter) != self.counters.get(&slot) {
                    slots.entry(slot).or_default();
                }
            }
            Selection::Written(slots)
        };
        let mut changes = if matches!(startup, Startup::Checkpoint) && watched.is_empty() {
            Vec::new()
        } else {
            collect(
                storage,
                flow,
                &mut self.wire,
                &selection,
                Some(&self.schema),
            )
            .map_err(|error| Fault::persistence(FaultKind::Journal, error))?
            .state
        };
        if changes.is_empty() && matches!(startup, Startup::Existing) {
            return Ok(());
        }
        let checkpoint = if matches!(startup, Startup::Checkpoint) {
            Some(
                collect(
                    storage,
                    flow,
                    &mut self.wire,
                    &Selection::All,
                    Some(&self.schema),
                )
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
            changes: if checkpoint.is_some() {
                Vec::new()
            } else {
                std::mem::take(&mut changes)
            },
        };
        let sequence = self.committed.checked_add(1).ok_or_else(|| {
            Fault::persistence(
                FaultKind::Journal,
                LoadError::Journal(JournalError::Encoding),
            )
        })?;
        self.journal
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .append(sequence, &self.schema, &commit, checkpoint.as_ref())
            .map_err(|error| Fault::persistence(FaultKind::Journal, LoadError::Journal(error)))?;
        if !watched.is_empty() {
            for change in changes.iter().chain(&commit.changes) {
                if let Some((concept, _)) = change.block().split_once('.')
                    && let Some((_, changed)) =
                        watched.iter_mut().find(|(name, _)| *name == concept)
                {
                    *changed = sequence;
                }
            }
        }
        self.committed = sequence;
        self.startup = Startup::Existing;
        self.next_trace = trace.checked_add(1);
        for entry in storage {
            if let Some(origin) = entry.owned
                && (selection.selected(origin.counter.index) || checkpoint.is_some())
                && let Some(&last) = flow.slot(origin.counter)
            {
                self.counters.insert(origin.counter.index, last);
            }
        }
        Ok(())
    }

    pub(crate) fn sequences(&self) -> CommitSequences {
        CommitSequences {
            committed: self.committed,
            durable: self.durable.load(Ordering::Acquire),
        }
    }

    pub(crate) fn sync(&self, stopped: &std::sync::OnceLock<Fault>) -> Result<u64, Fault> {
        let mut journal = self.journal.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(fault) = stopped.get() {
            return Err(fault.clone());
        }
        if self.durable.load(Ordering::Relaxed) < self.committed {
            let synced = journal.sync().and_then(|sequence| {
                if sequence == self.committed {
                    Ok(sequence)
                } else {
                    Err(JournalError::Unavailable)
                }
            });
            match synced {
                Ok(sequence) => self.durable.store(sequence, Ordering::Release),
                Err(error) => {
                    let fault = journal_fault(error);
                    let _ = stopped.set(fault.clone());
                    return Err(fault);
                }
            }
        }
        Ok(self.committed)
    }

    pub(crate) fn log_growth(&self) -> Option<LogGrowth> {
        self.journal
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .log_growth()
    }

    pub(crate) fn maintain(
        &self,
        work: impl FnOnce(&mut dyn Journal) -> Result<super::JournalMaintenance, LoadError>,
    ) -> Result<super::JournalMaintenance, LoadError> {
        work(&mut **self.journal.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn checkpoint(&self, storage: &[Storage], flow: &Flow) -> Result<(), Fault> {
        if !matches!(self.startup, Startup::Existing) {
            return Err(Fault::persistence(
                FaultKind::Journal,
                LoadError::CheckpointPendingCommit,
            ));
        }
        let mut journal = self.journal.lock().unwrap_or_else(PoisonError::into_inner);
        let fault = |error| Fault::persistence(FaultKind::Journal, error);
        if journal.request_checkpoint().map_err(fault)? == super::CheckpointRequest::Queued {
            return Ok(());
        }
        let snapshot = self.snapshot(storage, flow).map_err(fault)?;
        journal.checkpoint(&snapshot).map_err(journal_fault)
    }

    pub(crate) fn snapshot(&self, storage: &[Storage], flow: &Flow) -> Result<Snapshot, LoadError> {
        collect(
            storage,
            flow,
            &mut self.wire.clone(),
            &Selection::All,
            Some(&self.schema),
        )
    }
}

pub(crate) fn stored_wire(storage: &[Storage], wire: &WireCx) -> WireCx {
    let mut wire = wire.for_persistence();
    for entry in storage {
        if let Some(origin) = entry.owned {
            wire.use_stored_name(origin, entry.name());
        }
    }
    wire
}

pub(crate) fn collect(
    storage: &[Storage],
    flow: &Flow,
    wire: &mut WireCx,
    selection: &Selection,
    schema: Option<&SchemaDescription>,
) -> Result<Snapshot, LoadError> {
    wire.set_counter_limits(storage.iter().filter_map(|entry| {
        let origin = entry.owned?;
        Some((origin.unissued(), *flow.slot(origin.counter)?))
    }));
    wire.invalid_encoding();
    let mut state = Vec::new();
    for entry in storage {
        wire.stored_scope(&entry.name);
        let start = state.len();
        entry
            .collect(flow, wire, selection, &mut state)
            .map_err(|error| state_error(&entry.name, error.to_string()))?;
        if let Some(error) = wire.invalid_encoding() {
            return Err(state_error(&entry.name, error.to_string()));
        }
        if entry.name() == PENDING_AFTER
            && let Some(schema) = schema
        {
            for change in &state[start..] {
                if let Change::Row {
                    value: Some(value), ..
                } = change
                {
                    schema.after_payload(value)?;
                }
            }
        }
        if start != state.len()
            && let Some(allowed) = schema.and_then(|schema| {
                schema
                    .block(entry.name())
                    .and_then(|block| schema.row_origins(block))
            })
        {
            for change in &state[start..] {
                let id = match change {
                    Change::OrderEdits { edits, .. } => {
                        for edit in edits {
                            verify_parameter_origin(entry.name(), edit.id(), allowed)?;
                        }
                        continue;
                    }
                    Change::Row { id, .. } => id,
                    Change::Singleton {
                        value: Some(Value::List(parts)),
                        ..
                    } if let [Value::String(id), _] = parts.as_slice() => id,
                    _ => continue,
                };
                verify_parameter_origin(entry.name(), id, allowed)?;
            }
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

fn journal_fault(error: JournalError) -> Fault {
    Fault::persistence(FaultKind::Journal, LoadError::Journal(error))
}
