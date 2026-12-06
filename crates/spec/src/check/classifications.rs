//! Collects classification types and the stages that field types can refer to.

use std::collections::{BTreeSet, HashSet};

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{ClassificationType, Schema};
use crate::written::{Classification, Member, Name};

use super::fields;
use super::names::{Names, Scope};
use super::subsets::{Parents, Unbound};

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
    let mut parents = Parents::default();
    for block in &names.blocks {
        let (set, inherited) = match block.scope {
            Scope::Set(set) => (Some(set), &[][..]),
            Scope::Singleton(_) => (None, &[][..]),
            Scope::Subset => match parents.bind(block.declaration, names, schema) {
                Ok((set, _)) => (Some(set), fields::set_members(names, set)),
                Err(Unbound::Duplicate(set)) => {
                    for member in &block.declaration.members {
                        if let Member::Classification(line) = member {
                            reject(line, Some(set), &mut classifications);
                        }
                    }
                    continue;
                }
                Err(_) => continue,
            },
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
        let Some(name) = fields::name(member) else {
            continue;
        };
        if !names.insert(name) {
            if let Member::Classification(line) = member {
                reject(line, set, classifications);
            }
            continue;
        }
        match member {
            Member::Classification(line) => {
                collect_line(line, set, classifications, schema, diagnostics);
            }
            Member::Field(field) => {
                collect_block(
                    &field.members,
                    &[],
                    None,
                    classifications,
                    schema,
                    diagnostics,
                );
            }
            _ => {}
        }
    }
}

fn collect_line<'a>(
    line: &'a Classification,
    set: Option<usize>,
    classifications: &mut Classifications<'a>,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let name = &line.type_name.text;
    let mut values = HashSet::new();
    if let Some(repeated) = line.values.iter().find(|value| !values.insert(&value.text)) {
        diagnostics.push(errors::repeated_classification_value(
            line.at,
            name,
            &repeated.text,
        ));
        reject(line, set, classifications);
        return;
    }
    if let Some(known) = schema.classifications.iter().find(|ty| ty.name == *name) {
        if known.values.len() != values.len()
            || !known.values.iter().all(|value| values.contains(value))
        {
            diagnostics.push(errors::classification_values_differ(
                line.type_name.at,
                name,
            ));
            reject(line, set, classifications);
            return;
        }
    } else {
        schema.classifications.push(ClassificationType {
            name: name.clone(),
            values: line.values.iter().map(|value| value.text.clone()).collect(),
        });
    }
    let Some(set) = set else { return };
    if let Some(value) = line.values.iter().find(|value| {
        classifications
            .stages
            .iter()
            .any(|stage| stage.set == set && stage.value.text == value.text)
    }) {
        diagnostics.push(errors::shared_stage_value(
            line.at,
            &value.text,
            &schema.sets[set].name,
        ));
        reject(line, Some(set), classifications);
        return;
    }
    classifications
        .stages
        .extend(line.values.iter().map(|value| Stage {
            set,
            classification: name,
            value,
            at: line.at,
        }));
}

fn reject<'a>(
    line: &'a Classification,
    set: Option<usize>,
    classifications: &mut Classifications<'a>,
) {
    classifications.rejected_fields.insert(line.at);
    if let Some(set) = set {
        classifications
            .rejected_stages
            .extend(line.values.iter().map(|value| (set, value.text.as_str())));
    }
}
