use std::{
    any::Any,
    collections::{BTreeMap, BTreeSet},
    marker::PhantomData,
    sync::OnceLock,
};

use crate::{
    DispatchTrace, Fault, FaultKind, Key, Mark, Ref, RowRef,
    identity::{exhausted, namespace},
    persistence::{
        self, Alias, Journal, LoadError, LoadedState, LogGrowth, Persistence, SchemaDescription,
        Selection, Snapshot, StateBuilder, Storage,
        migration::{self, MigrationReport, Migrations},
    },
    relations::{Relations, Touched},
    savepoint::{UndoLog, Write},
    serving::{CommitMode, CommitSequences},
    wire::WireCx,
};

type Entropy = Box<dyn FnMut(&mut [u8]) -> Result<(), EntropyUnavailable> + Send + Sync>;

/// The supplied entropy source could not fill a buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntropyUnavailable;

/// The time supplied to a flow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(pub u64);

#[derive(Debug, PartialEq, Eq)]
pub enum Failure<E> {
    Refused(E),
    Fault(Fault),
}

pub struct Store {
    transaction: Transaction<'static, [(); 0]>,
    installed: BTreeMap<usize, (Relations, Touched)>,
    origins: u32,
    storage: Vec<Storage>,
    relations: Vec<Relations>,
    persistence: Option<Persistence>,
    commit_mode: CommitMode,
    stopped: OnceLock<Fault>,
    committed_now: u64,
    memory_sequence: u64,
    watched: Vec<(&'static str, u64)>,
    watched_slots: Vec<(usize, usize)>,
}

impl Store {
    pub fn new() -> Result<Self, Fault> {
        Self::with_entropy(|_| Err(EntropyUnavailable))
    }

    /// Creates a store with an app-supplied secure entropy source.
    ///
    /// The source must fill the entire buffer before returning success.
    pub fn with_entropy(
        entropy: impl FnMut(&mut [u8]) -> Result<(), EntropyUnavailable> + Send + Sync + 'static,
    ) -> Result<Self, Fault> {
        Ok(Self {
            transaction: Transaction {
                slots: Slots {
                    namespace: namespace()?,
                    values: SlotValues::Owned(Vec::new()),
                },
                journal: UndoLog::default(),
                durable: false,
                touched: BTreeMap::new(),
                fault: OnceLock::new(),
                reaction_path: Vec::new(),
                #[cfg(debug_assertions)]
                watch_writes: false,
                now: Time(0),
                random: 0,
                #[cfg(debug_assertions)]
                shuffle_seed: 0,
                entropy: Some(Box::new(entropy)),
                _tail: [],
            },
            installed: BTreeMap::new(),
            origins: 0,
            storage: Vec::new(),
            relations: Vec::new(),
            persistence: None,
            commit_mode: CommitMode::Immediate,
            stopped: OnceLock::new(),
            committed_now: 0,
            memory_sequence: 0,
            watched: Vec::new(),
            watched_slots: Vec::new(),
        })
    }

    /// Runs a flow to seed application state.
    pub fn startup<T, E>(
        &mut self,
        now: u64,
        seed: u64,
        action: impl FnOnce(&mut Flow<'static>) -> Result<T, E>,
    ) -> Result<T, Failure<E>> {
        self.named_flow("startup", now, seed, action)
    }

    /// Reads committed state in a flow with its own time and fault record.
    pub fn read<T, E>(
        &self,
        now: u64,
        read: impl FnOnce(&Flow<'_>) -> Result<T, E>,
    ) -> Result<T, Failure<E>> {
        if let Some(fault) = self.stopped() {
            return Err(Failure::Fault(fault.clone()));
        }
        let now = self.read_now(now);
        let mut reading = Transaction {
            slots: Slots {
                namespace: self.transaction.slots.namespace,
                values: SlotValues::Shared(self.transaction.slots.values()),
            },
            journal: UndoLog::default(),
            durable: self.transaction.durable,
            touched: BTreeMap::new(),
            fault: OnceLock::new(),
            reaction_path: Vec::new(),
            #[cfg(debug_assertions)]
            watch_writes: false,
            now: Time(now),
            random: 0,
            #[cfg(debug_assertions)]
            shuffle_seed: now,
            entropy: None,
            _tail: [],
        };
        let result = read(&reading);
        if let Some(fault) = reading.fault.take() {
            return Err(Failure::Fault(fault));
        }
        result.map_err(Failure::Refused)
    }

    pub fn read_now(&self, now: u64) -> u64 {
        now.max(self.committed_now)
    }

    pub fn store_id(&self) -> Option<[u8; 16]> {
        self.persistence
            .as_ref()
            .map(|persistence| persistence.store_id)
    }

    pub fn committed_now(&self) -> u64 {
        self.committed_now
    }

    pub fn flow<T, E>(
        &mut self,
        now: u64,
        seed: u64,
        action: impl FnOnce(&mut Flow<'static>) -> Result<T, E>,
    ) -> Result<T, Failure<E>> {
        self.named_flow("flow", now, seed, action)
    }

    /// Runs a flow with a name for its journal record.
    pub fn named_flow<T, E>(
        &mut self,
        name: &str,
        now: u64,
        seed: u64,
        action: impl FnOnce(&mut Flow<'static>) -> Result<T, E>,
    ) -> Result<T, Failure<E>> {
        if let Some(fault) = self.stopped() {
            return Err(Failure::Fault(fault.clone()));
        }
        let now = self.read_now(now);
        self.transaction.touched.clone_from(&self.installed);
        let running = Running(&mut self.transaction);
        let flow = &mut *running.0;
        flow.now = Time(now);
        flow.random = seed;
        #[cfg(debug_assertions)]
        {
            flow.shuffle_seed = seed;
        }
        flow.journal.begin();
        let result = action(flow);
        if let Some(fault) = flow.fault.take() {
            return Err(Failure::Fault(fault));
        }
        let value = result.map_err(Failure::Refused)?;
        for (relations, touched) in flow.touched.values() {
            relations.check(flow, touched).map_err(Failure::Fault)?;
        }
        let appended = self.persistence.as_mut().map_or(Ok(()), |persistence| {
            persistence.commit(&self.storage, flow, name, &mut self.watched)
        });
        if let Err(fault) = appended {
            if !matches!(
                fault.persistence_error(),
                Some(
                    LoadError::State { .. }
                        | LoadError::Journal(persistence::JournalError::Encoding)
                )
            ) {
                let _ = self.stopped.set(fault.clone());
            }
            return Err(Failure::Fault(fault));
        }
        // An in-memory server advances the durability watermark without a journal.
        if self.persistence.is_none() && self.commit_mode == CommitMode::Grouped {
            self.memory_sequence = self.memory_sequence.checked_add(1).ok_or_else(|| {
                Failure::Fault(Fault::at(FaultKind::IdentityExhausted, "commit sequence"))
            })?;
            for &(slot, concept) in &self.watched_slots {
                if flow.journal.wrote(slot) {
                    self.watched[concept].1 = self.memory_sequence;
                }
            }
        }
        self.committed_now = now;
        flow.journal.clear();
        self.installed.clear();
        drop(running);
        if self.commit_mode == CommitMode::Immediate {
            self.sync().map_err(Failure::Fault)?;
        }
        Ok(value)
    }

    /// Loads the journal into newly installed state and enables durable commits.
    pub fn open_journal(
        self,
        journal: Box<dyn Journal>,
        wire: &WireCx,
        schema: SchemaDescription,
        aliases: &[Alias<'_>],
    ) -> Result<Self, LoadError> {
        self.open_journal_with_migrations(journal, wire, schema, aliases, None)
    }

    /// Opens a journal and publishes any declared migration before startup.
    pub fn open_journal_with_migrations(
        mut self,
        mut journal: Box<dyn Journal>,
        wire: &WireCx,
        schema: SchemaDescription,
        aliases: &[Alias<'_>],
        migrations: Option<&Migrations<'_>>,
    ) -> Result<Self, LoadError> {
        let loaded = if migrations.is_some() {
            journal
                .migration()
                .map_err(LoadError::Journal)?
                .load_for_migration()?
        } else {
            journal.load_state()?
        };
        let previous = if let Some(loaded) = loaded {
            let changed = loaded.state.schema != schema;
            let (sequence, trace) = (loaded.last_sequence, loaded.last_trace);
            let migrated = self.restore_for_open(wire, &schema, loaded, aliases, migrations)?;
            if migrated {
                let snapshot = self.migration_snapshot(wire, &schema)?;
                let commit = persistence::ChangeSet {
                    request: "migration".into(),
                    now: self.committed_now,
                    trace: crate::TraceId(trace.0.checked_add(1).ok_or(LoadError::TraceExhausted)?),
                    changes: Vec::new(),
                };
                let sequence = sequence
                    .checked_add(1)
                    .ok_or(LoadError::Journal(persistence::JournalError::Encoding))?;
                let writer = journal.migration().map_err(LoadError::Journal)?;
                writer.finish_load().map_err(LoadError::Journal)?;
                writer
                    .append_migration(sequence, &schema, &commit, &snapshot)
                    .map_err(LoadError::Journal)?;
                if journal.sync().map_err(LoadError::Journal)? != sequence {
                    return Err(LoadError::Journal(persistence::JournalError::Unavailable));
                }
                Some((sequence, commit.trace, false))
            } else {
                if migrations.is_some() {
                    journal
                        .migration()
                        .map_err(LoadError::Journal)?
                        .finish_load()
                        .map_err(LoadError::Journal)?;
                }
                Some((sequence, trace, changed))
            }
        } else {
            None
        };
        self.transaction.durable = true;
        self.persistence = Some(Persistence::open(
            journal,
            wire,
            schema,
            previous,
            &self.storage,
            &self.transaction,
        )?);
        Ok(self)
    }

    /// Checks a migration on installed state without a journal or startup flow.
    pub fn verify_migration(
        mut self,
        wire: &WireCx,
        schema: &SchemaDescription,
        loaded: LoadedState,
        migrations: &Migrations<'_>,
    ) -> Result<MigrationReport, LoadError> {
        let before = migration::counts(&loaded.state);
        self.restore_for_open(wire, schema, loaded, &[], Some(migrations))?;
        let snapshot = self.migration_snapshot(wire, schema)?;
        let mut builder = StateBuilder::new(schema.clone());
        builder.apply_snapshot(snapshot.state)?;
        let after = migration::counts(&builder.finish()?);
        Ok(MigrationReport { before, after })
    }

    fn migration_snapshot(
        &self,
        wire: &WireCx,
        schema: &SchemaDescription,
    ) -> Result<Snapshot, LoadError> {
        persistence::collect(
            &self.storage,
            &self.transaction,
            &mut self.stored_wire(wire),
            &Selection::All,
            Some(schema),
        )
    }

    fn restore_for_open(
        &mut self,
        wire: &WireCx,
        schema: &SchemaDescription,
        mut loaded: LoadedState,
        aliases: &[Alias<'_>],
        migrations: Option<&Migrations<'_>>,
    ) -> Result<bool, LoadError> {
        let migrated = match migrations {
            Some(migrations) => migrations
                .migrate(&mut loaded.state, schema, aliases, loaded.committed_now)
                .map_err(|error| error.at(loaded.source.clone()))?,
            None => false,
        };
        let mut deferred = BTreeSet::new();
        if !migrated && loaded.state.schema != *schema {
            for entry in &self.storage {
                if let Some((relations, key)) = entry.new_requirement
                    && !loaded.state.schema.contains_renamed(entry.name(), aliases)
                {
                    deferred.insert((relations.index(), key));
                }
            }
        }
        self.restore_state(wire, schema, loaded, aliases, &deferred)?;
        Ok(migrated)
    }

    /// Rebuilds a store whose declarations have just been installed.
    pub fn restore(
        mut self,
        wire: &WireCx,
        schema: &SchemaDescription,
        replay: crate::persistence::Replay,
        aliases: &[Alias<'_>],
    ) -> Result<Self, LoadError> {
        self.restore_state(
            wire,
            schema,
            replay.into_loaded()?,
            aliases,
            &BTreeSet::new(),
        )?;
        Ok(self)
    }

    /// Checks and exports a replayed store without running application flows.
    pub fn snapshot_from_loaded(
        mut self,
        wire: &WireCx,
        schema: &SchemaDescription,
        loaded: LoadedState,
    ) -> Result<Snapshot, LoadError> {
        self.restore_state(wire, schema, loaded, &[], &BTreeSet::new())?;
        self.snapshot(wire)
    }

    fn restore_state(
        &mut self,
        wire: &WireCx,
        schema: &SchemaDescription,
        mut loaded: LoadedState,
        aliases: &[Alias<'_>],
        deferred: &BTreeSet<(usize, Key)>,
    ) -> Result<(), LoadError> {
        let flow = &mut self.transaction;
        let aliases = if loaded.state.schema == *schema {
            &[]
        } else {
            aliases
        };
        persistence::restore(
            &self.storage,
            flow,
            wire,
            schema,
            &mut loaded.state,
            &loaded.locations,
            aliases,
        )
        .map_err(|error| match error {
            LoadError::At { .. } => error,
            _ => error.at(loaded.source.clone()),
        })?;
        let locate = loaded
            .locations
            .locate(&self.storage, wire, &loaded.state.schema, aliases);
        let faults: Vec<_> = self
            .relations
            .iter()
            .flat_map(|relations| relations.check_all(flow, deferred, &locate))
            .collect();
        if !faults.is_empty() {
            return Err(LoadError::promises(faults, loaded.source));
        }
        flow.touched.clear();
        self.committed_now = loaded.committed_now;
        Ok(())
    }

    /// Exports committed rows and live identity counters at a durability barrier.
    pub fn snapshot(&self, wire: &WireCx) -> Result<Snapshot, LoadError> {
        if let Some(fault) = self.stopped() {
            return Err(fault
                .persistence_error()
                .cloned()
                .unwrap_or(LoadError::Journal(persistence::JournalError::Unavailable)));
        }
        match &self.persistence {
            Some(persistence) => {
                let sequences = persistence.sequences();
                if sequences.committed != sequences.durable {
                    return Err(LoadError::CheckpointPendingSync);
                }
                persistence.snapshot(&self.storage, &self.transaction)
            }
            None => persistence::collect(
                &self.storage,
                &self.transaction,
                &mut self.stored_wire(wire),
                &Selection::All,
                None,
            ),
        }
    }

    pub(crate) fn stored_wire(&self, wire: &WireCx) -> WireCx {
        persistence::stored_wire(&self.storage, wire)
    }

    /// Committed records since the latest snapshot, if tracked and nonempty.
    pub fn log_growth(&self) -> Option<LogGrowth> {
        self.persistence.as_ref().and_then(Persistence::log_growth)
    }

    pub fn sequences(&self) -> CommitSequences {
        self.persistence.as_ref().map_or(
            CommitSequences {
                committed: self.memory_sequence,
                durable: self.memory_sequence,
            },
            Persistence::sequences,
        )
    }

    /// Tracks the latest commit that changed each requested concept instance.
    pub fn watch_concepts(&mut self, concepts: &[&'static str]) {
        self.watched = concepts.iter().map(|&concept| (concept, 0)).collect();
        self.watched_slots.clear();
        if self.persistence.is_none() {
            for storage in &self.storage {
                if let Some((name, _)) = storage.name().split_once('.')
                    && let Some(concept) = concepts.iter().position(|&concept| concept == name)
                {
                    self.watched_slots
                        .extend(storage.slots().map(|slot| (slot, concept)));
                }
            }
        }
    }

    pub fn concept_changes(&self) -> &[(&'static str, u64)] {
        &self.watched
    }

    pub fn set_commit_mode(&mut self, mode: CommitMode) {
        self.commit_mode = mode;
    }

    pub fn sync(&self) -> Result<u64, Fault> {
        if let Some(fault) = self.stopped() {
            return Err(fault.clone());
        }
        self.persistence
            .as_ref()
            .map_or(Ok(self.memory_sequence), |persistence| {
                persistence.sync(&self.stopped)
            })
    }

    /// Maintains persistence at a durable writer boundary.
    pub fn maintain_journal(&self, now: u64) -> Result<(), Fault> {
        self.maintain(|journal| journal.maintain(now))
    }

    /// Finishes persistence while the live store can still repair a closed segment.
    pub fn finish_journal(&self) -> Result<(), Fault> {
        self.maintain(|journal| journal.finish())
    }

    fn maintain(
        &self,
        work: impl FnOnce(&mut dyn Journal) -> Result<persistence::JournalMaintenance, LoadError>,
    ) -> Result<(), Fault> {
        if let Some(fault) = self.stopped() {
            return Err(fault.clone());
        }
        if let Some(persistence) = &self.persistence {
            match persistence.maintain(work) {
                Ok(persistence::JournalMaintenance::Continue) => {}
                Ok(persistence::JournalMaintenance::RepairSnapshot) => self.checkpoint()?,
                Err(error) => {
                    let fault = Fault::persistence(FaultKind::Journal, error);
                    let _ = self.stopped.set(fault.clone());
                    return Err(fault);
                }
            }
        }
        Ok(())
    }

    /// Checkpoints the committed state after the first commit under the current schema.
    pub fn checkpoint(&self) -> Result<(), Fault> {
        if let Some(fault) = self.stopped() {
            return Err(fault.clone());
        }
        let sequences = self.sequences();
        if sequences.committed != sequences.durable {
            return Err(Fault::persistence(
                FaultKind::Journal,
                LoadError::CheckpointPendingSync,
            ));
        }
        if let Some(persistence) = &self.persistence
            && let Err(fault) = persistence.checkpoint(&self.storage, &self.transaction)
        {
            if !matches!(
                fault.persistence_error(),
                Some(LoadError::CheckpointPendingCommit)
            ) {
                let _ = self.stopped.set(fault.clone());
            }
            return Err(fault);
        }
        Ok(())
    }

    pub fn stopped(&self) -> Option<&Fault> {
        self.stopped.get()
    }

    pub(crate) fn register_storage(&mut self, storage: Storage) {
        self.storage.push(storage);
    }

    pub(crate) fn register_relations(&mut self, relations: Relations) {
        self.relations.push(relations);
    }

    pub(crate) fn slot<T: Send + Sync + 'static>(&mut self, value: T) -> Slot<T> {
        self.transaction.slots.insert(value)
    }

    pub(crate) fn get_mut<T: 'static>(&mut self, slot: Slot<T>) -> Option<&mut T> {
        self.transaction.slots.get_mut(slot)
    }

    pub(crate) fn next_origin(&mut self) -> Result<u32, Fault> {
        self.origins = self.origins.checked_add(1).ok_or_else(exhausted)?;
        Ok(self.origins)
    }

    pub(crate) fn installed(&mut self, index: usize, relations: Relations) -> &mut Touched {
        touched(&mut self.installed, index, relations)
    }
}

type SlotValue = Box<dyn Any + Send + Sync>;

enum SlotValues<'a> {
    Owned(Vec<SlotValue>),
    Shared(&'a [SlotValue]),
}

pub(crate) struct Slots<'a> {
    pub(crate) namespace: u32,
    values: SlotValues<'a>,
}

impl Slots<'_> {
    fn values(&self) -> &[SlotValue] {
        match &self.values {
            SlotValues::Owned(values) => values,
            SlotValues::Shared(values) => values,
        }
    }

    fn insert<T: Send + Sync + 'static>(&mut self, value: T) -> Slot<T> {
        let slot = Slot {
            namespace: self.namespace,
            index: self.values().len(),
            ty: PhantomData,
        };
        if let SlotValues::Owned(values) = &mut self.values {
            values.push(Box::new(value));
        }
        slot
    }

    fn get<T: 'static>(&self, slot: Slot<T>) -> Option<&T> {
        (slot.namespace == self.namespace).then_some(())?;
        self.values().get(slot.index)?.downcast_ref()
    }

    pub(crate) fn get_mut<T: 'static>(&mut self, slot: Slot<T>) -> Option<&mut T> {
        (slot.namespace == self.namespace).then_some(())?;
        match &mut self.values {
            SlotValues::Owned(values) => values.get_mut(slot.index)?.downcast_mut(),
            SlotValues::Shared(_) => None,
        }
    }
}

pub(crate) struct Slot<T> {
    pub(crate) namespace: u32,
    pub(crate) index: usize,
    ty: PhantomData<fn() -> T>,
}

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Slot<T> {}

/// A store's borrowed transaction. It cannot be moved out of a callback.
///
/// ```compile_fail,E0277
/// # use engine::Store;
/// # fn exchange(a: &mut Store, b: &mut Store) {
/// a.flow(0, 0, |outer| {
///     b.flow(0, 0, |inner| {
///         std::mem::swap(outer, inner);
///         Ok::<_, ()>(())
///     })
/// });
/// # }
/// ```
pub type Flow<'a> = Transaction<'a, [()]>;

pub struct Transaction<'a, Tail: ?Sized> {
    pub(crate) slots: Slots<'a>,
    pub(crate) journal: UndoLog,
    pub(crate) durable: bool,
    touched: BTreeMap<usize, (Relations, Touched)>,
    fault: OnceLock<Fault>,
    reaction_path: Vec<&'static str>,
    #[cfg(debug_assertions)]
    pub(crate) watch_writes: bool,
    now: Time,
    random: u64,
    #[cfg(debug_assertions)]
    shuffle_seed: u64,
    entropy: Option<Entropy>,
    // Callbacks see an unsized view, so they cannot replace the transaction.
    _tail: Tail,
}

impl Flow<'_> {
    pub fn savepoint(&self) -> Mark {
        self.journal.mark(self.slots.namespace)
    }

    pub fn first_fault(&self) -> Option<Fault> {
        self.fault.get().cloned()
    }

    pub fn faulted(&self) -> bool {
        self.fault.get().is_some()
    }

    /// Stops the flow with a fault raised by generated code.
    pub fn record_fault(&self, fault: Fault) {
        self.fault(fault);
    }

    #[cfg(debug_assertions)]
    pub(crate) fn wrote_between<T>(&self, start: Mark, end: Mark, relation: Slot<T>) -> bool {
        relation.namespace == self.slots.namespace
            && self
                .journal
                .wrote_between(self.slots.namespace, start, end, relation.index)
    }

    pub fn now(&self) -> Time {
        self.now
    }

    pub(crate) fn set_iter<I: Iterator>(
        &self,
        members: I,
    ) -> impl Iterator<Item = I::Item> + use<I> {
        #[cfg(debug_assertions)]
        {
            let mut members: Vec<_> = members.collect();
            let mut seed = self.shuffle_seed;
            for first in 0..members.len().saturating_sub(1) {
                let remaining = members.len() - first;
                let offset = (draw(&mut seed) % remaining as u64) as usize;
                members.swap(first, first + offset);
            }
            members.into_iter()
        }
        #[cfg(not(debug_assertions))]
        members
    }

    pub(crate) fn fault(&self, fault: Fault) {
        let _ = self.fault.set(fault);
    }

    pub(crate) fn missing_member(&mut self, key: Key, id: Option<Ref>) {
        let member = id.map_or_else(|| RowRef::singleton(key), |id| RowRef::row(key, id));
        self.fault(Fault::new(
            FaultKind::MissingMember,
            key.declaration(),
            vec![member],
        ));
    }

    pub(crate) fn slot<T: 'static>(&self, slot: Slot<T>) -> Option<&T> {
        self.slots.get(slot)
    }
}

impl Flow<'static> {
    /// Rolls back writes, but not identities, draws or faults. Stale marks are ignored.
    pub fn undo_to(&mut self, mark: Mark) {
        let namespace = self.slots.namespace;
        self.journal.undo_to(&mut self.slots, namespace, mark);
    }

    /// Records an unhandled refusal without replacing an earlier fault.
    pub fn record_dispatch_fault(&mut self, trace: DispatchTrace) {
        self.fault(Fault::unhandled(trace));
    }

    /// Runs a reaction with its name on the dispatch trace.
    pub fn in_reaction<T>(
        &mut self,
        name: &'static str,
        run: impl FnOnce(&mut Flow<'static>) -> T,
    ) -> T {
        self.reaction_path.push(name);
        let result = run(self);
        self.reaction_path.pop();
        result
    }

    /// Records an unhandled refusal at the current reaction path.
    pub fn record_refusal(&mut self, action: &'static str, code: crate::Code) {
        self.record_dispatch_fault(DispatchTrace {
            action,
            code,
            reaction_path: self.reaction_path.clone(),
        });
    }

    /// A non-cryptographic SplitMix64 draw.
    pub fn random(&mut self) -> u64 {
        draw(&mut self.random)
    }

    /// Draws secure bytes. A source failure faults the flow and returns zeros.
    pub fn entropy<const N: usize>(&mut self) -> [u8; N] {
        let mut bytes = [0; N];
        if self
            .entropy
            .as_mut()
            .is_none_or(|entropy| entropy(&mut bytes).is_err())
        {
            self.fault(Fault::at(FaultKind::EntropyUnavailable, "entropy"));
            bytes.fill(0);
        }
        bytes
    }

    pub(crate) fn slot_mut<T: 'static>(&mut self, slot: Slot<T>) -> Option<&mut T> {
        self.slots.get_mut(slot)
    }

    pub(crate) fn replace<T: 'static, V: Send + Sync + 'static>(
        &mut self,
        slot: Slot<T>,
        relations: Relations,
        value: V,
        replace: impl Fn(&mut T, V) -> V + Send + Sync + 'static,
    ) {
        self.replace_at(slot, relations, Write::Slot, value, replace);
    }

    pub(crate) fn replace_at<T: 'static, V: Send + Sync + 'static>(
        &mut self,
        slot: Slot<T>,
        relations: Relations,
        write: Write,
        value: V,
        replace: impl Fn(&mut T, V) -> V + Send + Sync + 'static,
    ) {
        let Some(current) = self.slots.get_mut(slot) else {
            return;
        };
        let old = replace(current, value);
        self.journal.push(
            Box::new(move |slots| {
                if let Some(slot) = slots.get_mut(slot) {
                    replace(slot, old);
                }
            }),
            relations.index(),
            slot.index,
            write,
        );
    }

    pub(crate) fn touched(&mut self, index: usize, relations: Relations) -> &mut Touched {
        touched(&mut self.touched, index, relations)
    }
}

fn draw(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut n = *state;
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}

fn touched(
    relations_touched: &mut BTreeMap<usize, (Relations, Touched)>,
    index: usize,
    relations: Relations,
) -> &mut Touched {
    &mut relations_touched
        .entry(index)
        .or_insert_with(|| (relations, Touched::default()))
        .1
}

struct Running<'a>(&'a mut Flow<'static>);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.journal.rollback(&mut self.0.slots, 0);
        self.0.touched.clear();
        self.0.fault.take();
        self.0.reaction_path.clear();
        #[cfg(debug_assertions)]
        {
            self.0.watch_writes = false;
        }
    }
}

pub trait FlowAccess {
    fn flow(&self) -> &Flow<'_>;
}

impl FlowAccess for &Flow<'_> {
    fn flow(&self) -> &Flow<'_> {
        self
    }
}

impl FlowAccess for &mut Flow<'static> {
    fn flow(&self) -> &Flow<'_> {
        self
    }
}
