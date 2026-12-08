use super::{Alias, Field, Row, compatibility::field_name, stage_row};
use crate::wire::Value;

pub(in crate::persistence) fn remap_row(
    value: &mut Value,
    old: &Row,
    new: &Row,
    old_path: &str,
    new_path: &str,
    aliases: &[Alias<'_>],
) {
    if old.fields.is_empty() && !new.fields.is_empty() && *value == Value::Null {
        *value = Value::Object(vec![]);
    }
    if let Value::Object(fields) = value {
        for (key, value) in fields.iter_mut() {
            let original = format!("{old_path}.{key}");
            if let Some(before) = old.fields.iter().find(|field| field.name == *key)
                && let Some(local) = field_name(&original, new_path, aliases)
                && let Some(after) = new.fields.iter().find(|field| field.name == local)
            {
                *key = local;
                remap_field(
                    value,
                    before,
                    after,
                    &original,
                    &format!("{new_path}.{key}"),
                    aliases,
                );
            }
        }
        for field in &new.fields {
            if !field.optional
                && field.collection.is_some()
                && !old.fields.iter().any(|before| {
                    field_name(&format!("{old_path}.{}", before.name), new_path, aliases).as_deref()
                        == Some(&field.name)
                })
            {
                fields.push((field.name.clone(), Value::List(vec![])));
            }
        }
    }
}

fn remap_field(
    value: &mut Value,
    old: &Field,
    new: &Field,
    old_path: &str,
    new_path: &str,
    aliases: &[Alias<'_>],
) {
    if let Value::List(items) = value {
        for item in items {
            match (&old.pair, &new.pair) {
                (None, Some(new)) => {
                    let mut row = Value::Null;
                    remap_row(&mut row, &Row::default(), new, old_path, new_path, aliases);
                    *item = Value::List(vec![std::mem::replace(item, Value::Null), row]);
                }
                (Some(old), Some(new)) => {
                    if let Value::List(pair) = item
                        && let [_, row] = pair.as_mut_slice()
                    {
                        if new.fields.is_empty() && *row == Value::Object(vec![]) {
                            *row = Value::Null;
                        }
                        remap_row(row, old, new, old_path, new_path, aliases);
                    }
                }
                _ => {}
            }
        }
    } else if let Value::Object(fields) = value
        && !old.stages.is_empty()
        && let Some(Value::String(variant)) = fields
            .iter()
            .find(|(key, _)| key == "kind")
            .map(|(_, value)| value)
    {
        let variant = variant.clone();
        if let Some((_, fields)) = fields.iter_mut().find(|(key, _)| key == "fields") {
            let empty = Row::default();
            remap_row(
                fields,
                stage_row(old, &variant).unwrap_or(&empty),
                stage_row(new, &variant).unwrap_or(&empty),
                &format!("{old_path}.{variant}"),
                &format!("{new_path}.{variant}"),
                aliases,
            );
        }
    } else if let Value::String(variant) = value
        && old.stages.is_empty()
        && !new.stages.is_empty()
    {
        let mut fields = Value::Object(vec![]);
        if let Some(row) = stage_row(new, variant) {
            remap_row(
                &mut fields,
                &Row::default(),
                row,
                old_path,
                new_path,
                aliases,
            );
        }
        *value = crate::wire::object(vec![
            ("kind", Value::String(std::mem::take(variant))),
            ("fields", fields),
        ]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persistence::Atom;

    #[test]
    fn an_optional_field_can_be_added_to_a_fieldless_row() {
        let old = Row::default();
        let new = Row {
            fields: vec![Field {
                name: "note".into(),
                optional: true,
                atom: Atom::Value("Text".into()),
                collection: None,
                pair: None,
                stages: vec![],
            }],
            unique: vec![],
        };
        let mut value = Value::Null;
        remap_row(&mut value, &old, &new, "Items", "Items", &[]);
        assert_eq!(value, Value::Object(vec![]));
    }
}
