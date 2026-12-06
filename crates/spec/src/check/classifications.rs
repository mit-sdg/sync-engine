//! Collects classification types and binds their stages before fields are checked.

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{ClassificationType, Schema, Subset, SubsetKind};
use crate::written::{Collection, FieldKind, Member};

use super::names::{Block, Names, Scope};

pub(super) fn collect(names: &Names<'_>, schema: &mut Schema, diagnostics: &mut Vec<Diagnostic>) {
    for block in &names.blocks {
        let set = match block.scope {
            Scope::Set(set) | Scope::Subset { set, .. } => Some(set),
            Scope::Singleton(_) => None,
        };
        collect_block(
            &block.declaration.members,
            set,
            &names.blocks,
            schema,
            diagnostics,
        );
    }
}

fn collect_block(
    members: &[Member],
    set: Option<usize>,
    blocks: &[Block<'_>],
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for member in members {
        let Member::Field(field) = member else {
            continue;
        };
        let FieldKind::Classification { type_name, values } = &field.kind else {
            if !field.members.is_empty() {
                collect_block(&field.members, None, blocks, schema, diagnostics);
            }
            continue;
        };
        let mut distinct: Vec<&str> = Vec::new();
        let mut repeated = None;
        for value in values {
            if distinct.contains(&value.text.as_str()) {
                repeated.get_or_insert(value);
            } else {
                distinct.push(value.text.as_str());
            }
        }
        let name = &type_name.text;
        if let Some(repeated) = repeated {
            diagnostics.push(errors::repeated_classification_value(
                field.at,
                name,
                &repeated.text,
            ));
        }
        if let Some(known) = schema.classifications.iter().find(|ty| ty.name == *name) {
            if known.values.len() != distinct.len()
                || !known
                    .values
                    .iter()
                    .all(|value| distinct.contains(&value.as_str()))
            {
                diagnostics.push(errors::classification_values_differ(type_name.at, name));
            }
        } else {
            if schema.sets.iter().any(|set| set.member == *name)
                || schema.parameters.contains(name)
                || schema
                    .singletons
                    .iter()
                    .any(|singleton| singleton.name == *name)
            {
                diagnostics.push(errors::classification_type_collision(type_name.at, name));
            }
            schema.classifications.push(ClassificationType {
                name: name.clone(),
                values: distinct.iter().map(|&value| value.to_owned()).collect(),
            });
        }
        if let Some(set) = set {
            for value in distinct {
                bind_stage(set, value, name, field.at, blocks, schema, diagnostics);
            }
        }
    }
}

fn bind_stage(
    set: usize,
    value: &str,
    classification: &str,
    at: Position,
    blocks: &[Block<'_>],
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let set_name = &schema.sets[set].name;
    let kind = SubsetKind::Stage {
        classification: classification.into(),
    };
    if let Some((index, subset)) = schema
        .subsets
        .iter_mut()
        .enumerate()
        .find(|(_, subset)| subset.set == *set_name && subset.qualifier == value)
    {
        match subset.kind {
            SubsetKind::Stage { .. } => {
                diagnostics.push(errors::shared_stage_value(at, value, set_name));
                return;
            }
            SubsetKind::Plain {
                collection: Collection::Set,
            } => {}
            _ => {
                if let Some(qualifier) = blocks
                    .iter()
                    .find(|block| block.scope == Scope::Subset { set, subset: index })
                    .and_then(|block| block.declaration.words.first())
                {
                    diagnostics.push(errors::stage_declaration(qualifier.at, value, set_name));
                }
            }
        }
        subset.kind = kind;
    } else {
        schema.subsets.push(Subset {
            qualifier: value.into(),
            set: set_name.clone(),
            kind,
            fields: Vec::new(),
            uniques: Vec::new(),
        });
    }
}
