use std::collections::{BTreeMap, BTreeSet};

use crate::wire::Value;

use super::{
    BlockKind, Change, Collection, LoadError, Replay, SchemaDescription, storage::state_error,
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
    pub source: Option<super::JournalLocation>,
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
        let changes = self
            .snapshot
            .into_iter()
            .flat_map(|snapshot| snapshot.state)
            .chain(self.changes.into_iter().flat_map(|commit| commit.changes));
        let state = builder
            .apply(changes)
            .and_then(|()| builder.finish())
            .map_err(|error| error.at(self.source.clone()))?;
        Ok(LoadedState {
            state,
            last_sequence: self.last_sequence,
            last_trace: self.last_trace,
            committed_now,
            source: self.source,
        })
    }
}

/// Folds durable changes in record order.
pub struct StateBuilder {
    state: StoredState,
    kinds: BTreeMap<String, BlockKind>,
}

impl StateBuilder {
    pub fn new(schema: SchemaDescription) -> Self {
        let kinds = schema
            .blocks
            .iter()
            .map(|block| (block.name.clone(), block.kind.clone()))
            .collect();
        Self {
            state: StoredState {
                schema,
                blocks: BTreeMap::new(),
            },
            kinds,
        }
    }

    pub fn apply(&mut self, changes: impl IntoIterator<Item = Change>) -> Result<(), LoadError> {
        for change in changes {
            let name = change.block();
            let (name, kind) = self
                .kinds
                .get_key_value(name)
                .ok_or_else(|| state_error(name, "Declaration is absent from the stored schema"))?;
            let block = self.state.blocks.entry(name.clone()).or_default();
            match change {
                Change::Counter { last, .. } if matches!(kind, BlockKind::Owned(_)) => {
                    if block.counter.is_some_and(|previous| previous > last) {
                        return Err(state_error(name, "Identity counter went backwards"));
                    }
                    block.counter = Some(last);
                }
                Change::Row { id, value, .. } if !singleton(kind) => {
                    if let Some(value) = value {
                        block.rows.insert(id, value);
                    } else {
                        block.rows.remove(&id);
                    }
                }
                Change::Singleton { value, .. } if singleton(kind) => block.singleton = Some(value),
                Change::Order { members, .. } if sequence(kind) => {
                    block.order = Some(members);
                }
                _ => {
                    return Err(state_error(
                        name,
                        "Change does not match the declaration kind",
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn finish(self) -> Result<StoredState, LoadError> {
        for declaration in &self.state.schema.blocks {
            let name = &declaration.name;
            let block = self.state.blocks.get(name.as_str());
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
            ) && matches!(block.and_then(|block| block.singleton.as_ref()), Some(None))
            {
                return Err(state_error(name, "Expected a required singleton row"));
            }
            if sequence(&declaration.kind) {
                let block = block.ok_or_else(|| state_error(name, "Missing sequence order"))?;
                let order = block
                    .order
                    .as_ref()
                    .ok_or_else(|| state_error(name, "Missing sequence order"))?;
                let members: BTreeSet<_> = order.iter().collect();
                if members.len() != order.len() || !members.into_iter().eq(block.rows.keys()) {
                    return Err(state_error(
                        name,
                        "Expected sequence order containing every member exactly once",
                    ));
                }
            }
        }
        self.state.verify_identities()?;
        Ok(self.state)
    }
}

impl StoredState {
    fn verify_identities(&self) -> Result<(), LoadError> {
        for declaration in &self.schema.blocks {
            let name = &declaration.name;
            if let Some(block) = self.blocks.get(name) {
                let allowed = self.schema.row_origins(declaration);
                for id in block.rows.keys() {
                    self.verify_identity(name, id, &declaration.kind)?;
                    if let Some(allowed) = allowed {
                        verify_parameter_origin(name, id, allowed)?;
                    }
                }
                if matches!(declaration.kind, BlockKind::SingletonSubset { .. })
                    && let Some(Some(value)) = &block.singleton
                {
                    let [Value::String(id), _] = value.as_list().unwrap_or(&[]) else {
                        return Err(state_error(
                            name,
                            "Expected singleton subset identity and row",
                        ));
                    };
                    self.verify_identity(name, id, &declaration.kind)?;
                    if let Some(allowed) = allowed {
                        verify_parameter_origin(name, id, allowed)?;
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) fn verify_identity(
        &self,
        block: &str,
        id: &str,
        kind: &BlockKind,
    ) -> Result<(), LoadError> {
        let Some((origin, number)) = id.rsplit_once('~') else {
            return Err(state_error(block, format!("Invalid row identity {id}")));
        };
        let number = number
            .parse::<u64>()
            .ok()
            .filter(|n| *n > 0 && n.to_string() == number);
        let counter = self.blocks.get(origin).and_then(|state| state.counter);
        if matches!(kind, BlockKind::Owned(_)) && origin != block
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
