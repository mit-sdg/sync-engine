#[cfg(test)]
mod oracle_tests;

pub(crate) mod locations;

use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::Arc,
};

use locations::{Locations, RecordLocation};

use crate::{sequence::TaggedOrder, wire::Value};

use super::{
    BlockKind, Change, Collection, JournalLocation, LoadError, OrderMembership, Replay,
    SchemaDescription, check_permutation, storage::state_error,
};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct BlockState {
    pub counter: Option<u64>,
    pub rows: BTreeMap<String, Value>,
    pub singleton: Option<Option<Value>>,
    pub order: Option<Vec<String>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct StoredState {
    pub schema: SchemaDescription,
    pub blocks: BTreeMap<String, BlockState>,
}

/// The latest stored state and its replay metadata.
#[derive(Debug, PartialEq, Eq)]
pub struct LoadedState {
    pub state: StoredState,
    pub last_sequence: u64,
    pub last_trace: crate::TraceId,
    pub committed_now: u64,
    pub source: Option<JournalLocation>,
    pub(crate) locations: Locations,
}

impl Replay {
    /// Folds the checkpoint and subsequent changes into stored state.
    pub fn into_state(self) -> Result<StoredState, LoadError> {
        Ok(self.into_loaded()?.state)
    }

    pub(crate) fn into_loaded(self) -> Result<LoadedState, LoadError> {
        if self.snapshot.is_none() && self.changes.is_empty() {
            return Err(state_error("store", "Missing store creation").at(self.source));
        }
        let mut builder = StateBuilder::new(self.schema);
        let committed_now = self
            .changes
            .iter()
            .map(|commit| commit.now)
            .fold(self.committed_now, u64::max);
        let fold = || {
            if let Some(snapshot) = self.snapshot {
                builder.apply_snapshot(snapshot.state)?;
            }
            for commit in self.changes {
                builder.apply_commit(commit.changes)?;
            }
            Ok::<_, LoadError>(builder)
        };
        fold()
            .map_err(|error| error.at(self.source.clone()))?
            .finish_loaded(
                self.last_sequence,
                self.last_trace,
                committed_now,
                self.source,
            )
    }
}

/// Folds durable changes in record order.
pub struct StateBuilder {
    schema: SchemaDescription,
    blocks: BTreeMap<String, ReplayBlock>,
    kinds: BTreeMap<String, BlockKind>,
}

#[derive(Default)]
struct ReplayBlock {
    counter: Option<u64>,
    rows: HashMap<String, (Value, Option<RecordLocation>)>,
    singleton: Option<(Option<Value>, Option<RecordLocation>)>,
    order: Option<TaggedOrder<String>>,
}

#[derive(Clone, Copy)]
#[cfg_attr(test, derive(PartialEq, Eq))]
enum Record {
    Snapshot,
    Commit,
}

impl StateBuilder {
    pub fn new(schema: SchemaDescription) -> Self {
        let kinds = schema
            .blocks
            .iter()
            .map(|block| (block.name.clone(), block.kind.clone()))
            .collect();
        let blocks = schema
            .blocks
            .iter()
            .filter(|block| sequence(&block.kind))
            .map(|block| {
                (
                    block.name.clone(),
                    ReplayBlock {
                        order: Some(TaggedOrder::new()),
                        ..Default::default()
                    },
                )
            })
            .collect();
        Self {
            schema,
            blocks,
            kinds,
        }
    }

    pub fn apply_snapshot(&mut self, changes: Vec<Change>) -> Result<(), LoadError> {
        self.blocks.clear();
        self.apply(changes, Record::Snapshot, None)?;
        self.check_orders()
    }

    pub fn apply_commit(&mut self, changes: Vec<Change>) -> Result<(), LoadError> {
        self.apply(changes, Record::Commit, None)
    }

    /// Replays a commit and remembers the frame that wrote each surviving row.
    pub fn apply_commit_at(
        &mut self,
        changes: Vec<Change>,
        file: &Arc<PathBuf>,
        offset: u64,
        sequence: u64,
    ) -> Result<(), LoadError> {
        let location = RecordLocation {
            file: Arc::clone(file),
            offset,
            sequence,
        };
        self.apply(changes, Record::Commit, Some(&location))
            .map_err(|error| error.at(Some(location.journal_location())))
    }

    fn apply(
        &mut self,
        changes: Vec<Change>,
        record: Record,
        location: Option<&RecordLocation>,
    ) -> Result<(), LoadError> {
        let mut touched = BTreeMap::new();
        let mut identities = Vec::new();
        for change in changes {
            let name = change.block();
            let (name, kind) = self
                .kinds
                .get_key_value(name)
                .ok_or_else(|| state_error(name, "Declaration is absent from the stored schema"))?;
            let block = self.blocks.entry(name.clone()).or_default();
            match change {
                Change::Counter { last, .. } if matches!(kind, BlockKind::Owned(_)) => {
                    if block.counter.is_some_and(|previous| previous > last) {
                        return Err(state_error(name, "Identity counter went backwards"));
                    }
                    block.counter = Some(last);
                }
                Change::Row { id, value, .. } if !singleton(kind) => {
                    identities.push((name, kind, id.clone()));
                    if matches!(record, Record::Commit) && sequence(kind) {
                        touched
                            .entry(name)
                            .or_insert_with(OrderMembership::new)
                            .track(id.clone(), || block.rows.contains_key(&id));
                    }
                    if let Some(value) = value {
                        block.rows.insert(id, (value, location.cloned()));
                    } else {
                        block.rows.remove(&id);
                    }
                }
                Change::Singleton { value, .. } if singleton(kind) => {
                    if matches!(kind, BlockKind::SingletonSubset { .. })
                        && let Some(value) = &value
                    {
                        let [Value::String(id), _] = value.as_list().unwrap_or(&[]) else {
                            return Err(state_error(
                                name,
                                "Expected singleton subset identity and row",
                            ));
                        };
                        identities.push((name, kind, id.clone()));
                    }
                    block.singleton = Some((value, location.cloned()));
                }
                Change::Order { members, .. }
                    if matches!(record, Record::Snapshot) && sequence(kind) =>
                {
                    if block.order.is_some() {
                        return Err(state_error(name, "Repeated sequence order"));
                    }
                    block.order = Some(
                        TaggedOrder::from_members(members).map_err(|id| bad_order(name, &id))?,
                    );
                }
                Change::OrderEdits { edits, .. }
                    if matches!(record, Record::Commit) && sequence(kind) =>
                {
                    let order = block
                        .order
                        .as_mut()
                        .ok_or_else(|| state_error(name, "Missing sequence order"))?;
                    let membership = touched.entry(name).or_insert_with(OrderMembership::new);
                    for edit in edits {
                        let id = edit.id();
                        membership
                            .edit(&edit, || block.rows.contains_key(id))
                            .and_then(|()| order.apply(&edit))
                            .map_err(|error| state_error(name, format!("{id}: {error}")))?;
                        identities.push((name, kind, id.clone()));
                    }
                }
                _ => {
                    return Err(state_error(
                        name,
                        "Change does not match the declaration kind",
                    ));
                }
            }
        }
        for (name, kind, id) in identities {
            let owned = match kind {
                BlockKind::Owned(_) => Some(name.as_str()),
                BlockKind::Subset(_) | BlockKind::SingletonSubset { .. } => name
                    .rsplit_once('.')
                    .map(|(parent, _)| parent)
                    .filter(|parent| matches!(self.kinds.get(*parent), Some(BlockKind::Owned(_)))),
                _ => None,
            };
            verify_identity(name, &id, owned, |origin| {
                self.blocks.get(origin).and_then(|state| state.counter)
            })?;
            if let Some(allowed) = self
                .schema
                .block(name)
                .and_then(|block| self.schema.row_origins(block))
            {
                verify_parameter_origin(name, &id, allowed)?;
            }
        }
        for (name, membership) in touched {
            if let Some(block) = self.blocks.get(name) {
                membership
                    .finish(|id| block.rows.contains_key(id))
                    .map_err(|id| {
                        state_error(
                            name,
                            format!(
                                "{id}: Expected sequence edits matching the changed row membership"
                            ),
                        )
                    })?;
            }
        }
        #[cfg(test)]
        oracle_tests::inject(self, record);
        Ok(())
    }

    pub fn finish(self) -> Result<StoredState, LoadError> {
        Ok(self.finish_state(None)?.0)
    }

    /// Finishes replay with its base and per-row write locations.
    pub fn finish_loaded(
        self,
        last_sequence: u64,
        last_trace: crate::TraceId,
        committed_now: u64,
        source: Option<JournalLocation>,
    ) -> Result<LoadedState, LoadError> {
        let (state, locations) = self.finish_state(source.as_ref())?;
        Ok(LoadedState {
            state,
            last_sequence,
            last_trace,
            committed_now,
            source,
            locations,
        })
    }

    fn check(&self) -> Result<(), LoadError> {
        for declaration in &self.schema.blocks {
            let name = &declaration.name;
            let block = self.blocks.get(name.as_str());
            if matches!(declaration.kind, BlockKind::Owned(_))
                && block.is_none_or(|block| block.counter.is_none())
            {
                return Err(state_error(name, "Missing identity counter"));
            }
            if singleton(&declaration.kind) && block.is_none_or(|block| block.singleton.is_none()) {
                return Err(state_error(name, "Missing singleton value"));
            }
            if matches!(
                declaration.kind,
                BlockKind::Singleton { required: true }
                    | BlockKind::SingletonSubset { required: true }
            ) && let Some((None, location)) = block.and_then(|block| block.singleton.as_ref())
            {
                return Err(state_error(name, "Expected a required singleton row")
                    .at(location.as_ref().map(RecordLocation::journal_location)));
            }
        }
        self.check_orders()
    }

    fn finish_state(
        self,
        source: Option<&JournalLocation>,
    ) -> Result<(StoredState, Locations), LoadError> {
        self.check().map_err(|error| match error {
            LoadError::At { .. } => error,
            _ => error.at(source.cloned()),
        })?;
        let mut locations = Locations::default();
        let state = StoredState {
            schema: self.schema,
            blocks: self
                .blocks
                .into_iter()
                .map(|(name, block)| {
                    let mut written = locations::BlockLocations::default();
                    let rows = block
                        .rows
                        .into_iter()
                        .map(|(id, (value, location))| {
                            if let Some(location) = location {
                                written.record(&id, location);
                            }
                            (id, value)
                        })
                        .collect();
                    let singleton = block.singleton.map(|(value, location)| {
                        written.singleton = location;
                        value
                    });
                    locations.insert(&name, written);
                    (
                        name,
                        BlockState {
                            counter: block.counter,
                            rows,
                            singleton,
                            order: block.order.map(TaggedOrder::into_members),
                        },
                    )
                })
                .collect(),
        };
        Ok((state, locations))
    }

    fn check_orders(&self) -> Result<(), LoadError> {
        for declaration in &self.schema.blocks {
            if sequence(&declaration.kind) {
                let name = &declaration.name;
                let block = self.blocks.get(name);
                let block = block.ok_or_else(|| state_error(name, "Missing sequence order"))?;
                let order = block
                    .order
                    .as_ref()
                    .ok_or_else(|| state_error(name, "Missing sequence order"))?;
                check_permutation(order.iter(), block.rows.keys()).map_err(|id| {
                    let location = block
                        .rows
                        .get(id)
                        .and_then(|(_, location)| location.as_ref());
                    bad_order(name, id).at(location.map(RecordLocation::journal_location))
                })?;
            }
        }
        Ok(())
    }
}

fn bad_order(block: &str, id: &str) -> LoadError {
    state_error(
        block,
        format!("{id}: Expected sequence order containing every member exactly once"),
    )
}

impl StoredState {
    pub(super) fn verify_identity(
        &self,
        block: &str,
        id: &str,
        kind: &BlockKind,
    ) -> Result<(), LoadError> {
        verify_identity(
            block,
            id,
            matches!(kind, BlockKind::Owned(_)).then_some(block),
            |origin| self.blocks.get(origin).and_then(|state| state.counter),
        )
    }
}

fn verify_identity(
    block: &str,
    id: &str,
    owned: Option<&str>,
    counter: impl FnOnce(&str) -> Option<u64>,
) -> Result<(), LoadError> {
    let Some((origin, number)) = id.rsplit_once('~') else {
        return Err(state_error(block, format!("Invalid row identity {id}")));
    };
    let number = number
        .parse::<u64>()
        .ok()
        .filter(|n| *n > 0 && n.to_string() == number);
    let counter = counter(origin);
    if owned == Some(origin) && origin == block && counter.is_none() {
        return Err(state_error(block, "Missing identity counter"));
    }
    if owned.is_some_and(|owned| owned != origin)
        || !number
            .zip(counter)
            .is_some_and(|(number, counter)| number <= counter)
    {
        return Err(state_error(
            block,
            format!("Row identity {id} is outside its origin counter"),
        ));
    }
    Ok(())
}

fn singleton(kind: &BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Singleton { .. } | BlockKind::SingletonSubset { .. }
    )
}

fn sequence(kind: &BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Owned(Collection::Seq)
            | BlockKind::Parameter {
                collection: Collection::Seq,
                ..
            }
            | BlockKind::Subset(Collection::Seq)
    )
}

pub(super) fn verify_parameter_origin(
    block: &str,
    id: &str,
    allowed: &[String],
) -> Result<(), LoadError> {
    if id
        .rsplit_once('~')
        .is_some_and(|(origin, _)| allowed.iter().any(|name| name == origin))
    {
        Ok(())
    } else {
        Err(state_error(
            block,
            format!("Row identity {id} has an origin outside its parameter"),
        ))
    }
}
