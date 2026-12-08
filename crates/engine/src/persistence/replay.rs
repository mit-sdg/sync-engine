use std::collections::{BTreeMap, BTreeSet};

use crate::{
    Flow,
    wire::{Value, WireCx},
};

use super::{
    Alias, BlockKind, Change, Collection, LoadError, SchemaDescription, StoredState, schema,
    state::verify_parameter_origin,
    storage::{Storage, state_error},
};

pub(crate) fn restore(
    storage: &[Storage],
    flow: &mut Flow,
    wire: &WireCx,
    current: &SchemaDescription,
    mut state: StoredState,
    aliases: &[Alias<'_>],
) -> Result<(), LoadError> {
    current
        .compatibility(&state.schema, aliases)
        .map_err(LoadError::Schema)?;
    materialize_parameters(&mut state, current, aliases)?;
    let mut blocks = BTreeMap::new();
    let mut stored = BTreeMap::new();
    let mut raw = state.blocks;
    let mut wire = wire.for_persistence();
    for old in &state.schema.blocks {
        let name = schema::renamed(&old.name, aliases);
        if let Some(state) = raw.remove(&old.name) {
            blocks.insert(name.clone(), state);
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

fn materialize_parameters(
    state: &mut StoredState,
    current: &SchemaDescription,
    aliases: &[Alias<'_>],
) -> Result<(), LoadError> {
    for old in &state.schema.blocks {
        if !matches!(
            old.kind,
            BlockKind::Parameter {
                collection: Collection::Set,
                ..
            }
        ) || !old.row.fields.is_empty()
            || state.blocks.contains_key(&old.name)
        {
            continue;
        }
        let name = schema::renamed(&old.name, aliases);
        let Some(new) = current
            .block(&name)
            .filter(|block| !block.row.fields.is_empty())
        else {
            continue;
        };
        let Some(allowed) = current.parameter_origins(&new.kind) else {
            continue;
        };

        // A fieldless parameter set stores its memberships only in its subsets.
        let mut implied = BTreeSet::new();
        for subset in &state.schema.blocks {
            if !matches!(
                subset.kind,
                BlockKind::Subset(_) | BlockKind::SingletonSubset { .. }
            ) || !subset
                .name
                .rsplit_once('.')
                .is_some_and(|(parent, _)| parent == old.name)
            {
                continue;
            }
            if let Some(members) = state.blocks.get(&subset.name) {
                implied.extend(members.rows.keys().cloned());
                if let Some(Some(Value::List(value))) = &members.singleton
                    && let [Value::String(id), _] = value.as_slice()
                {
                    implied.insert(id.clone());
                }
            }
        }
        if !implied.is_empty() {
            let rows = &mut state.blocks.entry(old.name.clone()).or_default().rows;
            for id in implied {
                if let Some((origin, number)) = id.rsplit_once('~') {
                    let origin = schema::renamed(origin, aliases);
                    verify_parameter_origin(&name, &format!("{origin}~{number}"), allowed)?;
                }
                rows.entry(id).or_insert(Value::Null);
            }
        }
    }
    Ok(())
}
