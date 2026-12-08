use std::collections::BTreeMap;

use crate::{
    Flow,
    wire::{Value, WireCx},
};

use super::{
    Alias, BlockKind, Change, LoadError, SchemaDescription, StoredState,
    parameters::materialize_parameters,
    schema,
    storage::{Storage, state_error},
};

pub(crate) fn restore(
    storage: &[Storage],
    flow: &mut Flow<'static>,
    wire: &WireCx,
    current: &SchemaDescription,
    mut state: StoredState,
    aliases: &[Alias<'_>],
) -> Result<(), LoadError> {
    for entry in storage {
        entry.check_restore_target(flow)?;
    }
    current
        .compatibility(&state.schema, aliases)
        .map_err(LoadError::Schema)?;
    schema::check_after_payloads(&state, current)?;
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
