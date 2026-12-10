use std::collections::BTreeSet;

use crate::wire::Value;

use super::{
    Alias, Atom, BlockKind, Collection, Field, LoadError, Row, SchemaDescription, StoredState,
    schema::{renamed, stage_row},
    state::verify_parameter_origin,
};

pub(super) fn materialize_parameters(
    state: &mut StoredState,
    current: &SchemaDescription,
    aliases: &[Alias<'_>],
) -> Result<BTreeSet<String>, LoadError> {
    let mut materialized = BTreeSet::new();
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
        let name = renamed(&old.name, aliases);
        if current
            .block(&name)
            .is_none_or(|block| block.row.fields.is_empty())
        {
            continue;
        };
        let Some(allowed) = state.schema.row_origins(old) else {
            continue;
        };

        let mut implied = BTreeSet::new();
        for block in &state.schema.blocks {
            let Some(stored) = state.blocks.get(&block.name) else {
                continue;
            };
            let singleton_subset = matches!(block.kind, BlockKind::SingletonSubset { .. });
            let child = (singleton_subset || matches!(block.kind, BlockKind::Subset(_)))
                && block
                    .name
                    .rsplit_once('.')
                    .is_some_and(|(parent, _)| parent == old.name);
            if child {
                implied.extend(stored.rows.keys().map(String::as_str));
            }
            for row in stored.rows.values() {
                references(row, &block.row, &old.name, &mut implied);
            }
            if let Some(Some(value)) = &stored.singleton {
                if singleton_subset {
                    if let Value::List(parts) = value
                        && let [Value::String(id), row] = parts.as_slice()
                    {
                        if child {
                            implied.insert(id);
                        }
                        references(row, &block.row, &old.name, &mut implied);
                    }
                } else {
                    references(value, &block.row, &old.name, &mut implied);
                }
            }
        }
        for id in &implied {
            state.verify_identity(&old.name, id, &old.kind)?;
            verify_parameter_origin(&old.name, id, allowed)?;
        }
        if !implied.is_empty() {
            let rows = implied
                .into_iter()
                .map(|id| (id.to_owned(), Value::Null))
                .collect();
            state.blocks.entry(old.name.clone()).or_default().rows = rows;
            materialized.insert(old.name.clone());
        }
    }
    Ok(materialized)
}

fn references<'a>(value: &'a Value, row: &Row, target: &str, found: &mut BTreeSet<&'a str>) {
    if let Value::Object(fields) = value {
        for (name, value) in fields {
            if let Some(field) = row.fields.iter().find(|field| field.name == *name) {
                if field.collection.is_some() {
                    if let Value::List(items) = value {
                        for item in items {
                            if let Some(pair) = &field.pair
                                && let Value::List(parts) = item
                                && let [key, row] = parts.as_slice()
                            {
                                reference(key, field, target, found);
                                references(row, pair, target, found);
                            } else {
                                reference(item, field, target, found);
                            }
                        }
                    }
                } else {
                    reference(value, field, target, found);
                }
            }
        }
    }
}

fn reference<'a>(value: &'a Value, field: &Field, target: &str, found: &mut BTreeSet<&'a str>) {
    if let Atom::Identity(set) = &field.atom
        && set == target
        && let Value::String(id) = value
    {
        found.insert(id);
    }
    if !field.stages.is_empty()
        && let Ok(Value::String(kind)) = value.required_field("kind")
        && let Some(stage) = stage_row(field, kind)
        && let Ok(fields) = value.required_field("fields")
    {
        references(fields, stage, target, found);
    }
}
