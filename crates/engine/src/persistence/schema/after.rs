use crate::{
    application::PENDING_AFTER,
    persistence::{LoadError, StoredState, storage::state_error},
    wire::Value,
};

use super::{AfterPayload, SchemaDescription};

pub(in crate::persistence) fn check_after_payloads(
    stored: &StoredState,
    current: &SchemaDescription,
) -> Result<(), LoadError> {
    let pending = stored
        .blocks
        .get(PENDING_AFTER)
        .into_iter()
        .flat_map(|block| block.rows.values());
    for value in pending {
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
                .any(|(field, current)| name == field && ty == current)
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
    }
    Ok(())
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
