use super::{Migration, Result, apply, error};
use crate::persistence::{Alias, LoadError, SchemaDescription, StoredState};

/// One generated schema description in release order.
pub struct SchemaVersion<'a> {
    pub version: &'a str,
    pub json: &'a [u8],
}

/// A declared migration between adjacent schema versions.
///
/// The author must make the step pure. Use the supplied rows and
/// [`Migration::now`] as inputs. Avoid clocks, randomness, files, and other
/// external state or effects.
pub struct Step {
    pub from: &'static str,
    pub to: &'static str,
    pub run: fn(&mut Migration<'_>) -> Result<()>,
}

/// An application's checked schema history and declared steps.
pub struct Migrations<'a> {
    schemas: Vec<(&'a str, SchemaDescription)>,
    steps: Vec<Option<&'a Step>>,
}

impl<'a> Migrations<'a> {
    /// Checks the history against the generated current schema and declared steps.
    pub fn new(
        versions: &[SchemaVersion<'a>],
        steps: &'a [Step],
        current: &SchemaDescription,
    ) -> Result<Self> {
        let mut schemas = Vec::new();
        for version in versions {
            if version.version.is_empty()
                || schemas.iter().any(|(name, _)| *name == version.version)
            {
                return Err(error(format!(
                    "Invalid or repeated schema version {:?}",
                    version.version
                )));
            }
            let schema = SchemaDescription::from_json(version.json).ok_or_else(|| {
                error(format!(
                    "Invalid schema history file for {}",
                    version.version
                ))
            })?;
            if let Some((previous, _)) = schemas.iter().find(|(_, previous)| *previous == schema) {
                return Err(error(format!(
                    "Schema versions {previous} and {} describe the same stored schema",
                    version.version
                )));
            }
            schemas.push((version.version, schema));
        }
        if schemas.last().is_none_or(|(_, newest)| newest != current) {
            return Err(error(
                "Current schema differs from the newest schema history file",
            ));
        }
        let edges: Vec<_> = schemas
            .windows(2)
            .map(|pair| {
                let [(from, before), (to, after)] = pair else {
                    return Err(error("Invalid schema history"));
                };
                let mut matching = steps
                    .iter()
                    .filter(|step| step.from == *from && step.to == *to);
                let step = matching.next();
                if matching.next().is_some() {
                    return Err(error(format!("Duplicate migration step {from} to {to}")));
                }
                if step.is_none() && after.compatibility(before, &[]).is_err() {
                    return Err(error(format!("Missing migration step {from} to {to}")));
                }
                Ok(step)
            })
            .collect::<Result<_>>()?;
        if steps.len() != edges.iter().flatten().count() {
            return Err(error(
                "Migration steps must connect adjacent schema history versions",
            ));
        }
        Ok(Self {
            schemas,
            steps: edges,
        })
    }

    /// Applies the registered steps to an in-memory store candidate.
    pub fn migrate(
        &self,
        state: &mut StoredState,
        current: &SchemaDescription,
        aliases: &[Alias<'_>],
        now: u64,
    ) -> Result<bool> {
        if self
            .schemas
            .last()
            .is_none_or(|(_, newest)| newest != current)
        {
            return Err(error(
                "Migration history does not describe the current schema",
            ));
        }
        if state.schema == *current {
            return Ok(false);
        }
        let direct = current.compatibility(&state.schema, aliases);
        let exact = self
            .schemas
            .iter()
            .position(|(_, schema)| *schema == state.schema);
        let start = match exact {
            Some(index) => Some(index),
            None => self.inexact_start(&state.schema, direct.is_ok())?,
        };
        let Some(start) = start else {
            return direct.map(|()| false).map_err(|issues| {
                error(format!(
                    "Stored schema matches no retained migration version\n{}",
                    LoadError::Schema(issues)
                ))
            });
        };
        if self.steps[start..].iter().all(Option::is_none) {
            return direct.map(|()| false).map_err(LoadError::Schema);
        }
        let (version, source) = &self.schemas[start];
        if state.schema != *source && source.compatibility(&state.schema, &[]).is_ok() {
            apply(state, source, None, now)
                .map_err(|cause| error(format!("Loading schema {version}: {cause}")))?;
            state.schema = source.clone();
        }
        for index in start..self.steps.len() {
            let (from, _) = &self.schemas[index];
            let (to, target) = &self.schemas[index + 1];
            apply(state, target, self.steps[index], now)
                .map_err(|cause| error(format!("{from} to {to}: {cause}")))?;
            state.schema = target.clone();
        }
        Ok(true)
    }

    fn inexact_start(&self, stored: &SchemaDescription, direct: bool) -> Result<Option<usize>> {
        let mut candidates = self
            .schemas
            .iter()
            .enumerate()
            .filter(|(_, (_, schema))| {
                stored.compatibility(schema, &[]).is_ok()
                    || schema.compatibility(stored, &[]).is_ok()
            })
            .map(|(index, _)| index);
        let Some(first) = candidates.next() else {
            return Ok(None);
        };
        let next_step = |index| {
            self.steps
                .iter()
                .skip(index)
                .position(Option::is_some)
                .map(|offset| index + offset)
        };
        let first_step = next_step(first);
        let mut last = first;
        for index in candidates {
            if next_step(index) != first_step {
                return Err(error(format!(
                    "Ambiguous stored schema: versions {} and {} require different migration steps",
                    self.schemas[first].0, self.schemas[index].0
                )));
            }
            last = index;
        }
        if direct && first_step.is_some() {
            return Err(error(format!(
                "Ambiguous stored schema: version {} requires migration steps, but the current schema accepts an additive upgrade",
                self.schemas[first].0
            )));
        }
        Ok(Some(last))
    }
}
