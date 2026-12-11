//! Declared changes between stored schema versions.

mod check;
mod history;
mod move_rows;
mod row;

use std::collections::BTreeSet;

use crate::{identity::parse_identity, wire::Value};

use super::{
    Block, BlockKind, Collection, LoadError, SchemaDescription, StoredState,
    parameters::materialize_parameters,
    schema::{additive_block, check_after_payloads, remap_row},
    storage::state_error,
};

pub use history::{Migrations, SchemaVersion, Step};
pub use row::{FieldValue, Row};

pub type Result<T> = std::result::Result<T, LoadError>;

/// A deterministic transformation of rows between two schema versions.
pub struct Migration<'a> {
    state: &'a mut StoredState,
    target: &'a SchemaDescription,
    mapped: BTreeSet<String>,
    materialized: BTreeSet<String>,
    failed: Option<LoadError>,
    now: u64,
}

impl Migration<'_> {
    /// The last committed time, in milliseconds since the epoch.
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Maps a block while preserving membership, identities, counters and order.
    pub fn rows(
        &mut self,
        block: &str,
        map: impl FnMut(&Row<'_>, &mut Row<'_>) -> Result<()>,
    ) -> Result<()> {
        let result = self.map_rows(block, map);
        if let Err(error) = &result {
            self.failed.get_or_insert_with(|| error.clone());
        }
        result
    }

    /// Converts an owned set to a seq, ordering its existing members by identity.
    pub fn order_by_identity(&mut self, block: &str) -> Result<()> {
        let result = self.set_to_seq(block);
        if let Err(error) = &result {
            self.failed.get_or_insert_with(|| error.clone());
        }
        result
    }

    fn set_to_seq(&mut self, block: &str) -> Result<()> {
        let old = self.state.schema.block(block);
        let new = self.target.block(block);
        let (Some(old), Some(new)) = (old, new) else {
            return Err(state_error(block, "Expected an old set and a new seq"));
        };
        if block.starts_with('$') || !owned_set_to_seq(old, new) || old.row != new.row {
            return Err(state_error(
                block,
                "Expected an owned set changing to a seq with the same row",
            ));
        }
        if !self.mapped.insert(block.into()) {
            return Err(state_error(block, "Declaration was mapped twice"));
        }
        let state = self.state.blocks.entry(block.into()).or_default();
        let mut members = state
            .rows
            .keys()
            .map(|id| {
                let (_, number) = parse_identity(id)
                    .ok_or_else(|| state_error(block, format!("Invalid row identity {id}")))?;
                Ok((number, id))
            })
            .collect::<Result<Vec<_>>>()?;
        members.sort_unstable_by_key(|&(number, _)| number);
        state.order = Some(members.into_iter().map(|(_, id)| id.clone()).collect());
        Ok(())
    }

    fn map_rows(
        &mut self,
        block: &str,
        mut map: impl FnMut(&Row<'_>, &mut Row<'_>) -> Result<()>,
    ) -> Result<()> {
        if block.starts_with('$') {
            return Err(state_error(block, "Engine state cannot be mapped"));
        }
        let old = self
            .state
            .schema
            .block(block)
            .ok_or_else(|| state_error(block, "Unknown old declaration"))?;
        let new = self
            .target
            .block(block)
            .ok_or_else(|| state_error(block, "Unknown new declaration"))?;
        if owned_set_to_seq(old, new) {
            return Err(state_error(
                block,
                "Use order_by_identity to change an owned set to a seq",
            ));
        }
        if !self.mapped.insert(block.into()) {
            return Err(state_error(block, "Declaration was mapped twice"));
        }
        let Some(state) = self.state.blocks.get_mut(block) else {
            return Ok(());
        };
        each_row(old, state, |id, value| {
            let mut convert = |value| {
                check::check_row(&self.state.schema, &old.row, &value, "")?;
                let old = Row::read(&old.row, value)?;
                convert_row(&old, new, self.target, &mut map)
            };
            *value = convert(std::mem::replace(value, Value::Null))
                .map_err(|error| state_error(block, format!("{id}: {error}")))?;
            Ok(())
        })
    }
}

pub(super) fn error(detail: impl Into<String>) -> LoadError {
    LoadError::Migration(detail.into())
}

fn apply(
    state: &mut StoredState,
    target: &SchemaDescription,
    step: Option<&Step>,
    now: u64,
) -> Result<()> {
    check_after_payloads(state, target, |_, error| error)?;
    for old in &state.schema.blocks {
        let Some(new) = target.block(&old.name) else {
            continue;
        };
        if old.kind != new.kind
            && !owned_set_to_seq(old, new)
            && !matches!(
                (&old.kind, &new.kind),
                (BlockKind::Singleton { .. }, BlockKind::Singleton { .. })
                    | (
                        BlockKind::SingletonSubset { .. },
                        BlockKind::SingletonSubset { .. }
                    )
            )
        {
            return Err(state_error(
                &old.name,
                "Migration cannot change the declaration's identity source or collection kind",
            ));
        }
        if let Some(before) = state.schema.row_origins(old)
            && target
                .row_origins(new)
                .is_none_or(|after| before.iter().any(|origin| !after.contains(origin)))
        {
            return Err(state_error(
                &old.name,
                "Migration cannot remove a parameter's identity origins",
            ));
        }
    }
    let materialized = materialize_parameters(state, target, &[])?;
    let mut migration = Migration {
        state,
        target,
        mapped: BTreeSet::new(),
        materialized,
        failed: None,
        now,
    };
    if let Some(step) = step {
        (step.run)(&mut migration)?;
        if let Some(error) = migration.failed {
            return Err(error);
        }
    }
    for old in &migration.state.schema.blocks {
        let mapped = migration.mapped.contains(&old.name);
        let Some(new) = target.block(&old.name) else {
            if mapped {
                continue;
            }
            return Err(state_error(
                &old.name,
                "Migration cannot remove a stored declaration",
            ));
        };
        if !mapped && !additive_block(old, new, &migration.state.schema, target) {
            return Err(state_error(
                &old.name,
                "Changed declaration was not mapped by the migration step",
            ));
        }
        let Some(block) = migration.state.blocks.get_mut(&old.name) else {
            continue;
        };
        if matches!(
            new.kind,
            BlockKind::Singleton { required: true } | BlockKind::SingletonSubset { required: true }
        ) && block.singleton == Some(None)
        {
            return Err(state_error(&old.name, "Expected a required singleton row"));
        }
        if !mapped && old.row != new.row {
            each_row(old, block, |_, value| {
                remap_row(value, &old.row, &new.row, &old.name, &new.name, &[]);
                Ok(())
            })?;
        }
    }
    Ok(())
}

fn owned_set_to_seq(old: &Block, new: &Block) -> bool {
    old.kind == BlockKind::Owned(Collection::Set) && new.kind == BlockKind::Owned(Collection::Seq)
}

fn convert_row(
    old: &Row<'_>,
    new: &Block,
    target: &SchemaDescription,
    map: &mut impl FnMut(&Row<'_>, &mut Row<'_>) -> Result<()>,
) -> Result<Value> {
    let mut new_row = Row::new(&new.row);
    map(old, &mut new_row)?;
    old.check_used()?;
    let value = new_row.finish();
    check::check_row(target, &new.row, &value, "")?;
    Ok(value)
}

fn each_row(
    block: &Block,
    state: &mut super::BlockState,
    mut visit: impl FnMut(&str, &mut Value) -> Result<()>,
) -> Result<()> {
    for (id, row) in &mut state.rows {
        visit(id, row)?;
    }
    if let Some(Some(row)) = &mut state.singleton {
        if matches!(block.kind, BlockKind::SingletonSubset { .. }) {
            let Value::List(parts) = row else {
                return Err(state_error(
                    &block.name,
                    "Expected singleton subset identity and row",
                ));
            };
            let [Value::String(id), row] = parts.as_mut_slice() else {
                return Err(state_error(
                    &block.name,
                    "Expected singleton subset identity and row",
                ));
            };
            visit(id, row)?;
        } else {
            visit("singleton", row)?;
        }
    }
    Ok(())
}

/// Row and stage counts before and after checking a migration.
pub struct MigrationReport {
    pub before: Vec<BlockCount>,
    pub after: Vec<BlockCount>,
}

/// Counts for one stored declaration.
pub struct BlockCount {
    pub block: String,
    pub rows: usize,
    pub stages: Vec<(String, usize)>,
}

pub(crate) fn counts(state: &StoredState) -> Vec<BlockCount> {
    state
        .schema
        .blocks
        .iter()
        .map(|block| {
            let mut count = BlockCount {
                block: block.name.clone(),
                rows: 0,
                stages: Vec::new(),
            };
            count_stages(&block.row, None, "", &mut count.stages);
            if let Some(stored) = state.blocks.get(&block.name) {
                for row in stored.rows.values() {
                    count.rows += 1;
                    count_stages(&block.row, Some(row), "", &mut count.stages);
                }
                if let Some(Some(row)) = &stored.singleton {
                    let row = if matches!(block.kind, BlockKind::SingletonSubset { .. }) {
                        row.as_list().ok().and_then(|parts| parts.get(1))
                    } else {
                        Some(row)
                    };
                    count.rows += 1;
                    count_stages(&block.row, row, "", &mut count.stages);
                }
            }
            count
        })
        .collect()
}

fn count_stages(
    row: &super::Row,
    value: Option<&Value>,
    path: &str,
    counts: &mut Vec<(String, usize)>,
) {
    for field in &row.fields {
        if field.stages.is_empty() && field.pair.is_none() {
            continue;
        }
        let value = value.and_then(|value| value.field(&field.name).ok().flatten());
        let path = check::child(path, &field.name);
        if let Some(pair) = &field.pair {
            if let Some(items) = value.and_then(|value| value.as_list().ok()) {
                for item in items {
                    let row = item.as_list().ok().and_then(|parts| parts.get(1));
                    count_stages(pair, row, &path, counts);
                }
            } else {
                count_stages(pair, None, &path, counts);
            }
        }
        let kind = value.and_then(|value| value.required_field("kind").ok());
        for stage in &field.stages {
            let path = check::child(&path, &stage.name);
            let selected = matches!(kind, Some(Value::String(kind)) if kind == &stage.name);
            if let Some((_, count)) = counts.iter_mut().find(|(stage, _)| stage == &path) {
                *count += usize::from(selected);
            } else {
                counts.push((path.clone(), usize::from(selected)));
            }
            let fields = value
                .filter(|_| selected)
                .and_then(|value| value.required_field("fields").ok());
            count_stages(&stage.row, fields, &path, counts);
        }
    }
}
