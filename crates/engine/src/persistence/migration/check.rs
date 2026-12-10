use std::collections::BTreeSet;

use crate::wire::Value;

use super::{Result, error};
use crate::persistence::{Atom, BlockKind, Collection, Field, Row, SchemaDescription};

pub(super) fn check_row(
    schema: &SchemaDescription,
    row: &Row,
    value: &Value,
    path: &str,
) -> Result<()> {
    if row.fields.is_empty() && *value == Value::Null {
        return Ok(());
    }
    let fields = value
        .as_object()
        .map_err(|_| expected(path, "a row object"))?;
    let mut seen = BTreeSet::new();
    for (name, _) in fields {
        if !seen.insert(name.as_str()) {
            return Err(expected(&child(path, name), "one field value"));
        }
        if !row.fields.iter().any(|field| field.name == *name) {
            return Err(error(format!("Unknown field {}", child(path, name))));
        }
    }
    for field in &row.fields {
        let name = &field.name;
        let path = child(path, name);
        match value.field(name).ok().flatten() {
            None | Some(Value::Null) if field.optional => {}
            None => return Err(error(format!("Missing field {path}"))),
            Some(value) => check_field(schema, field, value, &path)?,
        }
    }
    Ok(())
}

fn check_field(schema: &SchemaDescription, field: &Field, value: &Value, path: &str) -> Result<()> {
    let Some(collection) = field.collection else {
        return check_atom(schema, field, value, path);
    };
    let items = value.as_list().map_err(|_| expected(path, "a list"))?;
    let mut seen = std::collections::HashSet::new();
    for item in items {
        let key = if let Some(row) = &field.pair {
            let [key, value] = item.as_list().unwrap_or(&[]) else {
                return Err(expected(path, "a key and row pair"));
            };
            check_row(schema, row, value, path)?;
            key
        } else {
            item
        };
        if (collection == Collection::Set || field.pair.is_some()) && !seen.insert(key) {
            return Err(expected(path, "distinct members"));
        }
        check_atom(schema, field, key, path)?;
    }
    Ok(())
}

fn check_atom(schema: &SchemaDescription, field: &Field, value: &Value, path: &str) -> Result<()> {
    match &field.atom {
        Atom::Classification { values, .. } => {
            let (tag, fields) = if field.stages.is_empty() {
                (value, None)
            } else {
                let tag = value
                    .required_field("kind")
                    .map_err(|_| expected(path, "a stage"))?;
                let fields = value
                    .required_field("fields")
                    .map_err(|_| expected(path, "stage fields"))?;
                if value.as_object().is_ok_and(|object| object.len() != 2) {
                    return Err(expected(path, "a stage with only kind and fields"));
                }
                (tag, Some(fields))
            };
            let Value::String(tag) = tag else {
                return Err(expected(path, "a classification value"));
            };
            if !values.contains(tag) {
                return Err(error(format!(
                    "Unknown classification value {tag:?} in field {path}"
                )));
            }
            if let Some(fields) = fields {
                if let Some(stage) = field.stages.iter().find(|stage| stage.name == *tag) {
                    check_row(schema, &stage.row, fields, &child(path, tag))?;
                } else if fields != &Value::Object(vec![]) {
                    return Err(expected(path, "empty stage fields"));
                }
            }
        }
        Atom::Identity(set) => {
            let identity = match value {
                Value::String(id) => id.rsplit_once('~'),
                _ => None,
            };
            let Some((origin, number)) = identity else {
                return Err(expected(path, "a stored identity"));
            };
            if origin.is_empty()
                || !number
                    .parse::<u64>()
                    .is_ok_and(|n| n > 0 && n.to_string() == number)
            {
                return Err(expected(path, "a stored identity"));
            }
            if let Some(block) = schema.block(set) {
                let valid = if let Some(origins) = schema.row_origins(block) {
                    origins.iter().any(|allowed| allowed == origin)
                } else {
                    match block.kind {
                        BlockKind::Owned(_) => origin == set,
                        BlockKind::Subset(_) | BlockKind::SingletonSubset { .. } => set
                            .rsplit_once('.')
                            .is_some_and(|(parent, _)| parent == origin),
                        _ => true,
                    }
                };
                if !valid {
                    return Err(error(format!("Field {path} has an identity outside {set}")));
                }
            }
        }
        Atom::Value(_) => {}
    }
    Ok(())
}

pub(super) fn child(path: &str, field: &str) -> String {
    if path.is_empty() {
        field.into()
    } else {
        format!("{path}.{field}")
    }
}

fn expected(path: &str, shape: &str) -> crate::persistence::LoadError {
    error(format!("Field {path} expected {shape}"))
}
