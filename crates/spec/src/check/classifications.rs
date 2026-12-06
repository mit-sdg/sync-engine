//! Collects classification types and binds their stages before fields are checked.

use std::collections::HashSet;

use crate::errors::{self, Diagnostic};
use crate::schema::{ClassificationType, Schema, Subset, SubsetKind};
use crate::written::{Count, FieldKind, Member, Name};

use super::fields::field_name;
use super::names::{Names, Scope};

pub(super) fn collect(names: &Names<'_>, schema: &mut Schema, diagnostics: &mut Vec<Diagnostic>) {
    // The first written classification supplies the type's value order.
    let mut blocks: Vec<_> = names.blocks.iter().collect();
    blocks.sort_by_key(|block| block.declaration.at);
    let mut collected = Vec::new();
    for block in &blocks {
        collect_block(
            &block.declaration.members,
            Some(block.scope),
            &mut collected,
            schema,
            diagnostics,
        );
    }
    let mut declared = HashSet::new();
    for block in blocks {
        if let Scope::Subset { subset, .. } = block.scope
            && declared.insert(subset)
            && matches!(schema.subsets[subset].kind, SubsetKind::Stage { .. })
            && block.declaration.count != Count::Set
            && let Some(qualifier) = block.declaration.words.first()
        {
            diagnostics.push(errors::stage_declaration(
                qualifier.at,
                &qualifier.text,
                &schema.subsets[subset].set,
            ));
        }
    }
}

fn collect_block(
    members: &[Member],
    scope: Option<Scope>,
    collected: &mut Vec<(Scope, String)>,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for member in members {
        let Member::Field(field) = member else {
            continue;
        };
        let FieldKind::Classification { type_name, values } = &field.kind else {
            if !field.members.is_empty() {
                collect_block(&field.members, None, collected, schema, diagnostics);
            }
            continue;
        };
        if let Some(scope) = scope {
            // Sibling subsets have separate fields and share the parent set's stages.
            let pair = (
                scope,
                field_name(field.name.as_ref(), std::slice::from_ref(type_name)),
            );
            if collected.contains(&pair) {
                continue;
            }
            collected.push(pair);
        }
        let mut distinct: Vec<&Name> = Vec::new();
        let mut repeated = None;
        for value in values {
            if distinct.iter().any(|known| known.text == value.text) {
                repeated.get_or_insert(value);
            } else {
                distinct.push(value);
            }
        }
        let name = &type_name.text;
        if let Some(repeated) = repeated {
            diagnostics.push(errors::repeated_classification_value(
                repeated.at,
                name,
                &repeated.text,
            ));
        }
        if let Some(known) = schema.classifications.iter().find(|ty| ty.name == *name) {
            if known.values.len() != distinct.len()
                || !known
                    .values
                    .iter()
                    .all(|value| distinct.iter().any(|written| written.text == *value))
            {
                diagnostics.push(errors::classification_values_differ(type_name.at, name));
            }
        } else {
            if schema.sets.iter().any(|set| set.member == *name)
                || schema
                    .singletons
                    .iter()
                    .any(|singleton| singleton.name == *name)
            {
                diagnostics.push(errors::classification_type_collision(type_name.at, name));
            }
            schema.classifications.push(ClassificationType {
                name: name.clone(),
                values: distinct.iter().map(|value| value.text.clone()).collect(),
            });
        }
        if let Some(Scope::Set(set) | Scope::Subset { set, .. }) = scope {
            let mut shared = None;
            for value in distinct {
                if !bind_stage(set, &value.text, name, schema) {
                    shared.get_or_insert(value);
                }
            }
            if let Some(value) = shared {
                diagnostics.push(errors::shared_stage_value(
                    value.at,
                    &value.text,
                    &schema.sets[set].name,
                ));
            }
        }
    }
}

fn bind_stage(set: usize, value: &str, classification: &str, schema: &mut Schema) -> bool {
    let set_name = &schema.sets[set].name;
    let kind = SubsetKind::Stage {
        classification: classification.into(),
    };
    if let Some(subset) = schema
        .subsets
        .iter_mut()
        .find(|subset| subset.set == *set_name && subset.qualifier == value)
    {
        if matches!(subset.kind, SubsetKind::Stage { .. }) {
            return false;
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
    true
}
