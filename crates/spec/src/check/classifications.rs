//! Collects classification types and the stages that field types can refer to.

use std::collections::{BTreeSet, HashSet};

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{ClassificationType, Schema};
use crate::written::{Field, FieldKind, Member, Name};

use super::fields;
use super::names::{Names, Scope};

pub(super) struct Stage<'a> {
    pub set: usize,
    pub classification: &'a str,
    pub value: &'a Name,
    pub at: Position,
}

#[derive(Default)]
pub(super) struct Classifications<'a> {
    pub stages: Vec<Stage<'a>>,
    pub rejected_fields: BTreeSet<Position>,
    pub rejected_stages: HashSet<(usize, &'a str)>,
}

pub(super) fn collect<'a>(
    names: &Names<'a>,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) -> Classifications<'a> {
    let mut classifications = Classifications::default();
    for block in &names.blocks {
        let (set, inherited) = match block.scope {
            Scope::Set(set) => (Some(set), &[][..]),
            Scope::Singleton(_) => (None, &[][..]),
            Scope::Subset { set, .. } => (Some(set), fields::set_members(names, set)),
            Scope::DuplicateSubset(set) => {
                for member in &block.declaration.members {
                    if let Member::Field(Field {
                        at,
                        kind: FieldKind::Classification { values, .. },
                        ..
                    }) = member
                    {
                        reject(*at, values, Some(set), &mut classifications);
                    }
                }
                continue;
            }
        };
        collect_block(
            &block.declaration.members,
            inherited,
            set,
            &mut classifications,
            schema,
            diagnostics,
        );
    }
    classifications
}

fn collect_block<'a>(
    members: &'a [Member],
    inherited: &[Member],
    set: Option<usize>,
    classifications: &mut Classifications<'a>,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut names: HashSet<_> = inherited.iter().filter_map(fields::name).collect();
    for member in members {
        let Member::Field(field) = member else {
            continue;
        };
        let Some(name) = fields::name(member) else {
            continue;
        };
        let distinct = names.insert(name);
        if let FieldKind::Classification { type_name, values } = &field.kind {
            if distinct {
                collect_line(
                    field.at,
                    type_name,
                    values,
                    set,
                    classifications,
                    schema,
                    diagnostics,
                );
            } else {
                reject(field.at, values, set, classifications);
            }
        } else if distinct {
            collect_block(
                &field.members,
                &[],
                None,
                classifications,
                schema,
                diagnostics,
            );
        }
    }
}

fn collect_line<'a>(
    at: Position,
    type_name: &'a Name,
    written_values: &'a [Name],
    set: Option<usize>,
    classifications: &mut Classifications<'a>,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let name = &type_name.text;
    let mut values = HashSet::new();
    if let Some(repeated) = written_values
        .iter()
        .find(|value| !values.insert(&value.text))
    {
        diagnostics.push(errors::repeated_classification_value(
            at,
            name,
            &repeated.text,
        ));
        reject(at, written_values, set, classifications);
        return;
    }
    if let Some(known) = schema.classifications.iter().find(|ty| ty.name == *name) {
        if known.values.len() != values.len()
            || !known.values.iter().all(|value| values.contains(value))
        {
            diagnostics.push(errors::classification_values_differ(type_name.at, name));
            reject(at, written_values, set, classifications);
            return;
        }
    } else {
        schema.classifications.push(ClassificationType {
            name: name.clone(),
            values: written_values
                .iter()
                .map(|value| value.text.clone())
                .collect(),
        });
    }
    let Some(set) = set else { return };
    if let Some(value) = written_values.iter().find(|value| {
        classifications
            .stages
            .iter()
            .any(|stage| stage.set == set && stage.value.text == value.text)
    }) {
        diagnostics.push(errors::shared_stage_value(
            at,
            &value.text,
            &schema.sets[set].name,
        ));
        reject(at, written_values, Some(set), classifications);
        return;
    }
    classifications
        .stages
        .extend(written_values.iter().map(|value| Stage {
            set,
            classification: name,
            value,
            at,
        }));
}

fn reject<'a>(
    at: Position,
    written_values: &'a [Name],
    set: Option<usize>,
    classifications: &mut Classifications<'a>,
) {
    classifications.rejected_fields.insert(at);
    if let Some(set) = set {
        classifications.rejected_stages.extend(
            written_values
                .iter()
                .map(|value| (set, value.text.as_str())),
        );
    }
}
