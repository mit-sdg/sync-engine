use crate::{
    application::PENDING_AFTER,
    persistence::{LoadError, StoredState, storage::state_error},
    wire::Value,
};

use super::{AfterPayload, SchemaDescription};

pub(in crate::persistence) fn check_after_payloads(
    stored: &StoredState,
    current: &SchemaDescription,
    locate: impl Fn(&str, LoadError) -> LoadError,
) -> Result<(), LoadError> {
    let pending = stored
        .blocks
        .get(PENDING_AFTER)
        .into_iter()
        .flat_map(|block| &block.rows);
    for (id, value) in pending {
        check_payload(stored, current, value).map_err(|error| locate(id, error))?;
    }
    Ok(())
}

fn check_payload(
    stored: &StoredState,
    current: &SchemaDescription,
    value: &Value,
) -> Result<(), LoadError> {
    let before = stored.schema.after_payload(value)?;
    let reaction = &before.reaction;
    let after = current
        .after_payloads
        .iter()
        .find(|payload| &payload.reaction == reaction)
        .ok_or_else(|| {
            state_error(
                PENDING_AFTER,
                format!("Pending reaction {reaction} was removed"),
            )
        })?;
    if before.version != after.version {
        return Err(state_error(
            PENDING_AFTER,
            format!("Changed payload version of pending reaction {reaction}"),
        ));
    }
    for (name, ty) in &before.fields {
        if !after
            .fields
            .iter()
            .any(|(field, current)| name == field && compatible_type(ty, current))
        {
            return Err(state_error(
                PENDING_AFTER,
                format!("Changed type or normalization of pending field {reaction}.{name}"),
            ));
        }
    }
    if before.fields.len() != after.fields.len() {
        return Err(state_error(
            PENDING_AFTER,
            format!("Added payload fields to pending reaction {reaction}"),
        ));
    }
    Ok(())
}

fn compatible_type(stored: &Value, current: &Value) -> bool {
    let (Value::List(stored), Value::List(current)) = (stored, current) else {
        return stored == current;
    };
    match (stored.as_slice(), current.as_slice()) {
        (
            [
                Value::String(old_tag),
                Value::String(old_concept),
                Value::String(old_name),
                Value::List(old_values),
            ],
            [
                Value::String(new_tag),
                Value::String(new_concept),
                Value::String(new_name),
                Value::List(new_values),
            ],
        ) if old_tag == "classification" && new_tag == "classification" => {
            old_concept == new_concept
                && old_name == new_name
                && old_values.iter().all(|value| new_values.contains(value))
        }
        (
            [Value::String(old_tag), Value::List(old_origins)],
            [Value::String(new_tag), Value::List(new_origins)],
        ) if old_tag == "identity" && new_tag == "identity" => old_origins
            .iter()
            .all(|origin| new_origins.contains(origin)),
        // Row fields and collection elements carry their type descriptions in nested lists.
        _ => {
            stored.len() == current.len()
                && stored
                    .iter()
                    .zip(current)
                    .all(|(old, new)| compatible_type(old, new))
        }
    }
}

impl SchemaDescription {
    pub(in crate::persistence) fn after_payload(
        &self,
        value: &Value,
    ) -> Result<&AfterPayload, LoadError> {
        let Ok(Value::String(reaction)) = value.required_field("reaction") else {
            return Err(state_error(
                PENDING_AFTER,
                "Expected a named after reaction",
            ));
        };
        let payload = self
            .after_payloads
            .iter()
            .find(|payload| &payload.reaction == reaction)
            .ok_or_else(|| {
                state_error(
                    PENDING_AFTER,
                    format!("Missing stored schema for pending reaction {reaction}"),
                )
            })?;
        if value.required_field("version") != Ok(&Value::Integer(payload.version.into())) {
            return Err(state_error(
                PENDING_AFTER,
                format!("Unexpected payload version for pending reaction {reaction}"),
            ));
        }
        Ok(payload)
    }
}
