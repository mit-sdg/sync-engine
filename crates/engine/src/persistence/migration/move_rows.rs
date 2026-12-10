use std::collections::BTreeMap;

use crate::{
    persistence::{
        Atom, BlockKind, BlockState, Collection, Row as Description, SchemaDescription,
        state::verify_parameter_origin, storage::state_error,
    },
    wire::Value,
};

use super::{Migration, Result, Row, check, convert_row};

impl Migration<'_> {
    /// Adds rows missing from an unchanged parameter's set using their owned rows.
    pub fn backfill_parameter(
        &mut self,
        source: &str,
        destination: &str,
        map: impl FnMut(&Row<'_>, &mut Row<'_>) -> Result<()>,
    ) -> Result<()> {
        let result = self.backfill_missing_rows(source, destination, map);
        if let Err(error) = &result {
            self.failed.get_or_insert_with(|| error.clone());
        }
        result
    }

    fn backfill_missing_rows(
        &mut self,
        source: &str,
        destination: &str,
        mut map: impl FnMut(&Row<'_>, &mut Row<'_>) -> Result<()>,
    ) -> Result<()> {
        let stored = &self.state.schema;
        let old = stored
            .block(source)
            .filter(|block| !source.starts_with('$') && matches!(block.kind, BlockKind::Owned(_)))
            .ok_or_else(|| state_error(source, "Expected an old owned set or seq"))?;
        let new = self
            .target
            .block(destination)
            .filter(|block| {
                !destination.starts_with('$')
                    && stored.block(destination) == Some(*block)
                    && matches!(
                        block.kind,
                        BlockKind::Parameter {
                            collection: Collection::Set,
                            ..
                        }
                    )
            })
            .ok_or_else(|| state_error(destination, "Expected an unchanged parameter's set"))?;
        let origins = self.target.row_origins(new).unwrap_or_default();
        if !origins.iter().any(|origin| origin == source) {
            return Err(state_error(
                destination,
                "Expected the owned set as an identity origin",
            ));
        }
        let existing = self.state.blocks.get(destination);
        let mut rows = BTreeMap::new();
        if let Some(block) = self.state.blocks.get(source) {
            for (id, value) in &block.rows {
                if existing.is_some_and(|block| block.rows.contains_key(id)) {
                    continue;
                }
                let mut convert = || {
                    check::check_row(stored, &old.row, value, "")?;
                    let old = Row::read(&old.row, value.clone())?;
                    let mut new_row = Row::new(&new.row);
                    map(&old, &mut new_row)?;
                    let row = new_row.finish();
                    check::check_row(self.target, &new.row, &row, "")?;
                    Ok::<_, crate::persistence::LoadError>(row)
                };
                let row = convert()
                    .map_err(|error| state_error(destination, format!("{id}: {error}")))?;
                rows.insert(id.clone(), row);
            }
        }
        if !rows.is_empty() {
            self.state
                .blocks
                .entry(destination.into())
                .or_default()
                .rows
                .extend(rows);
        }
        Ok(())
    }

    /// Moves an owned set or seq into a parameter's set, using an old field as the row identity.
    pub fn move_rows(
        &mut self,
        source: &str,
        destination: &str,
        key: &str,
        map: impl FnMut(&Row<'_>, &mut Row<'_>) -> Result<()>,
    ) -> Result<()> {
        let result = self.move_owned_rows(source, destination, key, map);
        if let Err(error) = &result {
            self.failed.get_or_insert_with(|| error.clone());
        }
        result
    }

    fn move_owned_rows(
        &mut self,
        source: &str,
        destination: &str,
        key: &str,
        mut map: impl FnMut(&Row<'_>, &mut Row<'_>) -> Result<()>,
    ) -> Result<()> {
        let stored = &self.state.schema;
        let old = stored
            .block(source)
            .filter(|block| !source.starts_with('$') && matches!(block.kind, BlockKind::Owned(_)))
            .ok_or_else(|| state_error(source, "Expected an old owned set or seq"))?;
        if self.target.block(source).is_some() {
            return Err(state_error(
                source,
                "Moved declaration must leave the schema",
            ));
        }
        if self.mapped.contains(source) {
            return Err(state_error(source, "Declaration was moved twice"));
        }
        let new = self
            .target
            .block(destination)
            .filter(|block| {
                !block.row.fields.is_empty()
                    && matches!(
                        block.kind,
                        BlockKind::Parameter {
                            collection: Collection::Set,
                            ..
                        }
                    )
            })
            .ok_or_else(|| state_error(destination, "Expected a parameter's set with fields"))?;
        if destination.starts_with('$')
            || self.mapped.contains(destination)
            || stored
                .block(destination)
                .is_some_and(|block| block.kind != new.kind || !block.row.fields.is_empty())
            || (self.state.blocks.contains_key(destination)
                && !self.materialized.contains(destination))
        {
            return Err(state_error(
                destination,
                "Move needs an unused parameter's set",
            ));
        }
        for schema in [stored, self.target] {
            if let Some(reference) = reference_to(schema, source) {
                return Err(state_error(
                    source,
                    format!("Stored reference from {reference}"),
                ));
            }
        }
        if !old.row.fields.iter().any(|field| {
            field.name == key
                && field.collection.is_none()
                && matches!(field.atom, Atom::Identity(_))
        }) {
            return Err(state_error(
                source,
                format!("Expected an identity field for move key {key}"),
            ));
        }
        let origins = self.target.row_origins(new).unwrap_or_default();
        let mut rows = BTreeMap::new();
        if let Some(block) = self.state.blocks.get(source) {
            for (id, value) in &block.rows {
                let mut convert = || {
                    check::check_row(stored, &old.row, value, "")?;
                    let row = Row::read(&old.row, value.clone())?;
                    let Some(identity) = row.get(key) else {
                        return Err(super::error(format!("Missing move key {key}")));
                    };
                    let Value::String(identity) = &*identity else {
                        return Err(super::error(format!(
                            "Expected an identity in move key {key}"
                        )));
                    };
                    self.state
                        .verify_identity(destination, identity, &new.kind)?;
                    verify_parameter_origin(destination, identity, origins)?;
                    if rows.contains_key(identity) {
                        return Err(super::error(format!(
                            "Duplicate move key {key}: {identity}"
                        )));
                    }
                    row.drop(key)?;
                    rows.insert(
                        identity.clone(),
                        convert_row(&row, new, self.target, &mut map)?,
                    );
                    Ok(())
                };
                convert().map_err(|error| state_error(source, format!("{id}: {error}")))?;
            }
        }
        // A move can supply the fields for members implied by the old schema.
        if let Some(existing) = self.state.blocks.get(destination)
            && let Some(id) = existing.rows.keys().find(|id| !rows.contains_key(*id))
        {
            return Err(state_error(
                destination,
                format!("{id}: Missing moved row for implied member"),
            ));
        }
        self.state.blocks.remove(source);
        self.state.blocks.insert(
            destination.into(),
            BlockState {
                rows,
                ..BlockState::default()
            },
        );
        self.mapped.insert(source.into());
        self.mapped.insert(destination.into());
        Ok(())
    }
}

fn reference_to(schema: &SchemaDescription, source: &str) -> Option<String> {
    for block in &schema.blocks {
        if matches!(
            block.kind,
            BlockKind::Subset(_) | BlockKind::SingletonSubset { .. }
        ) && block
            .name
            .rsplit_once('.')
            .is_some_and(|(parent, _)| parent == source)
        {
            return Some(block.name.clone());
        }
        if let Some(field) = reference_in_row(&block.row, &block.name, source) {
            return Some(field);
        }
    }
    for (parameter, origins) in &schema.parameters {
        if origins.iter().any(|origin| origin == source) {
            return Some(parameter.clone());
        }
    }
    for payload in &schema.after_payloads {
        for (field, shape) in &payload.fields {
            if payload_refers_to(shape, source) {
                return Some(check::child(&payload.reaction, field));
            }
        }
    }
    None
}

fn reference_in_row(row: &Description, path: &str, source: &str) -> Option<String> {
    for field in &row.fields {
        let path = check::child(path, &field.name);
        if let Atom::Identity(set) = &field.atom
            && (set == source
                || set
                    .rsplit_once('.')
                    .is_some_and(|(parent, _)| parent == source))
        {
            return Some(path);
        }
        if let Some(pair) = &field.pair
            && let Some(reference) = reference_in_row(pair, &path, source)
        {
            return Some(reference);
        }
        for stage in &field.stages {
            if let Some(reference) =
                reference_in_row(&stage.row, &check::child(&path, &stage.name), source)
            {
                return Some(reference);
            }
        }
    }
    None
}

fn payload_refers_to(shape: &Value, source: &str) -> bool {
    let Value::List(parts) = shape else {
        return false;
    };
    if let [Value::String(kind), Value::List(origins)] = parts.as_slice()
        && kind == "identity"
    {
        return origins
            .iter()
            .any(|origin| matches!(origin, Value::String(name) if name == source));
    }
    parts.iter().any(|part| payload_refers_to(part, source))
}
