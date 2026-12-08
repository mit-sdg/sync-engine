use std::collections::BTreeMap;

use crate::{
    Flow,
    wire::{Value, WireCx},
};

use super::{
    Alias, BlockKind, Change, Collection, LoadError, Replay, SchemaDescription, schema,
    storage::{Storage, state_error},
};

#[derive(Default)]
struct BlockState {
    counter: Option<u64>,
    rows: BTreeMap<String, Value>,
    singleton: Option<Option<Value>>,
    order: Option<Vec<String>>,
}

impl BlockState {
    fn apply(&mut self, change: Change, wire: &WireCx) -> Result<(), LoadError> {
        let block = change.block().to_owned();
        match change {
            Change::Counter { last, .. } => {
                if self.counter.is_some_and(|previous| previous > last) {
                    return Err(state_error(&block, "Identity counter went backwards"));
                }
                self.counter = Some(last);
            }
            Change::Row { id, value, .. } => {
                let id = wire
                    .persisted_identity(&id)
                    .and_then(|id| wire.persisted_name(id))
                    .map_err(|error| state_error(&block, error.to_string()))?;
                if let Some(value) = value {
                    self.rows.insert(id, value);
                } else {
                    self.rows.remove(&id);
                }
            }
            Change::Singleton { value, .. } => self.singleton = Some(value),
            Change::Order { members, .. } => self.order = Some(members),
        }
        Ok(())
    }
}

pub(crate) fn restore(
    storage: &[Storage],
    flow: &mut Flow,
    wire: &WireCx,
    current: &SchemaDescription,
    replay: Replay,
    aliases: &[Alias<'_>],
) -> Result<(), LoadError> {
    current
        .compatibility(&replay.schema, aliases)
        .map_err(LoadError::Schema)?;
    if replay.snapshot.is_none() && replay.changes.is_empty() {
        return Err(state_error("store", "Missing store creation"));
    }
    let old_blocks: BTreeMap<_, _> = replay
        .schema
        .blocks
        .iter()
        .map(|block| (block.name.as_str(), schema::renamed(&block.name, aliases)))
        .collect();
    let mut blocks = BTreeMap::<String, BlockState>::new();
    let changes = replay
        .snapshot
        .into_iter()
        .flat_map(|snapshot| snapshot.state)
        .chain(replay.changes.into_iter().flat_map(|commit| commit.changes));
    for change in changes {
        let name = change.block();
        let Some(current_name) = old_blocks.get(name) else {
            return Err(state_error(
                name,
                "Declaration is absent from the stored schema",
            ));
        };
        blocks
            .entry(current_name.clone())
            .or_default()
            .apply(change, wire)?;
    }
    let mut wire = wire.clone();
    let mut stored = BTreeMap::new();
    for old in &replay.schema.blocks {
        let name = schema::renamed(&old.name, aliases);
        let state = blocks.get(&name);
        if matches!(old.kind, BlockKind::Owned(_))
            && state.is_none_or(|state| state.counter.is_none())
        {
            return Err(state_error(&name, "Missing identity counter"));
        }
        if matches!(
            old.kind,
            BlockKind::Owned(Collection::Seq)
                | BlockKind::Parameter(Collection::Seq)
                | BlockKind::Subset(Collection::Seq)
        ) && state.is_none_or(|state| state.order.is_none())
        {
            return Err(state_error(&name, "Missing sequence order"));
        }
        if matches!(
            old.kind,
            BlockKind::Singleton { .. } | BlockKind::SingletonSubset { .. }
        ) && state.is_none_or(|state| state.singleton.is_none())
        {
            return Err(state_error(&name, "Missing singleton value"));
        }
        stored.insert(name, old);
    }
    for entry in storage {
        let Some(state) = blocks.remove(entry.name()) else {
            continue;
        };
        let old = stored.get(entry.name()).copied();
        let new = current.block(entry.name());
        let remap = |value: &mut Value| {
            if let (Some(old), Some(new)) = (old, new)
                && (old.row != new.row || old.name != new.name)
            {
                let row = if matches!(old.kind, BlockKind::SingletonSubset { .. }) {
                    if let Value::List(fields) = value
                        && let [_, row] = fields.as_mut_slice()
                    {
                        row
                    } else {
                        return;
                    }
                } else {
                    value
                };
                schema::remap_row(row, &old.row, &new.row, &old.name, &new.name, aliases);
            }
        };
        let name = entry.name();
        wire.stored_scope(name);
        let mut apply = |change| {
            let result = entry.apply(flow, &wire, change);
            flow.journal.clear();
            result.map_err(|error| state_error(name, error.to_string()))
        };
        if let Some(last) = state.counter {
            apply(Change::Counter {
                block: name.into(),
                last,
            })?;
        }
        for (id, mut value) in state.rows {
            remap(&mut value);
            apply(Change::Row {
                block: name.into(),
                id,
                value: Some(value),
            })?;
        }
        if let Some(mut value) = state.singleton {
            if let Some(value) = &mut value {
                remap(value);
            }
            apply(Change::Singleton {
                block: name.into(),
                value,
            })?;
        }
        if let Some(members) = state.order {
            apply(Change::Order {
                block: name.into(),
                members,
            })?;
        }
    }
    for (name, state) in blocks {
        if !state.rows.is_empty()
            || state.singleton.is_some()
            || state.counter.is_some()
            || state.order.is_some()
        {
            return Err(state_error(&name, "No storage for declaration"));
        }
    }
    Ok(())
}
