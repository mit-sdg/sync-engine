//! Collects classification types and binds their stages before fields are checked.

use std::collections::HashSet;

use crate::errors::{self, Diagnostic};
use crate::schema::{ClassificationType, Schema, Subset, SubsetKind};
use crate::written::{Count, Field, FieldKind, Name};

use super::fields::field_name;
use super::names::{Names, Scope, written_fields};

pub(super) fn collect(names: &Names<'_>, schema: &mut Schema, diagnostics: &mut Vec<Diagnostic>) {
    let mut pending = Vec::new();
    for block in &names.blocks {
        let mut local = HashSet::new();
        for declaration in &block.declarations {
            for field in written_fields(&declaration.members) {
                let mut found = Vec::new();
                collect_field(field, Some(block.scope), schema, &mut found);
                if local.insert(field_name(field)) && !found.is_empty() {
                    pending.push((block.scope, field, found));
                }
            }
        }
    }
    // Stage links can be declared later. Report only errors on fields that
    // do not repeat a name from an enclosing block.
    for (scope, field, found) in pending {
        let name = field_name(field);
        if !scope.ancestors(schema).any(|ancestor| {
            names.blocks.iter().any(|block| {
                block.scope == ancestor
                    && written_fields(&block.declarations[0].members)
                        .any(|field| field_name(field) == name)
            })
        }) {
            diagnostics.extend(found);
        }
    }
    for block in &names.blocks {
        if let Scope::Subset { subset, .. } = block.scope
            && matches!(schema.subsets[subset].kind, SubsetKind::Stage { .. })
        {
            for declaration in &block.declarations {
                if declaration.count != Count::Set
                    && let Some(qualifier) = declaration.words.first()
                {
                    diagnostics.push(errors::stage_declaration(
                        qualifier.at,
                        &qualifier.text,
                        &schema.subsets[subset].set,
                    ));
                }
            }
        }
    }
}

fn collect_field(
    field: &Field,
    scope: Option<Scope>,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let FieldKind::Classification { type_name, values } = &field.kind {
        collect_classification(type_name, values, scope, schema, diagnostics);
    } else {
        let mut local = HashSet::new();
        for child in written_fields(&field.members) {
            if local.insert(field_name(child)) {
                collect_field(child, None, schema, diagnostics);
            } else {
                collect_field(child, None, schema, &mut Vec::new());
            }
        }
    }
}

fn collect_classification(
    type_name: &Name,
    values: &[Name],
    scope: Option<Scope>,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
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
    let (set, own_subset) = match scope {
        Some(Scope::Set(set)) => (set, None),
        Some(Scope::Subset { set, subset }) => (set, Some(subset)),
        _ => return,
    };
    bind_stages(set, own_subset, distinct, name, schema, diagnostics);
}

fn bind_stages(
    set: usize,
    own_subset: Option<usize>,
    values: Vec<&Name>,
    classification: &str,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut shared = None;
    let set_name = &schema.sets[set].name;
    let within = own_subset.map(|subset| schema.subsets[subset].qualifier.clone());
    for value in values {
        let kind = SubsetKind::Stage {
            classification: classification.into(),
            within: within.clone(),
        };
        if let Some(subset) = schema
            .subsets
            .iter()
            .position(|subset| subset.set == *set_name && subset.qualifier == value.text)
        {
            if own_subset == Some(subset) {
                diagnostics.push(errors::own_subset_as_stage(value.at, &value.text, set_name));
            } else if matches!(schema.subsets[subset].kind, SubsetKind::Stage { .. }) {
                shared.get_or_insert(value);
            } else if own_subset.is_some_and(|owner| {
                Scope::Subset { set, subset: owner }
                    .ancestors(schema)
                    .any(|ancestor| ancestor == Scope::Subset { set, subset })
            }) {
                diagnostics.push(errors::stage_inheritance_cycle(
                    value.at,
                    &value.text,
                    set_name,
                ));
            } else {
                schema.subsets[subset].kind = kind;
            }
        } else {
            schema.subsets.push(Subset {
                qualifier: value.text.clone(),
                set: set_name.clone(),
                kind,
                fields: Vec::new(),
                uniques: Vec::new(),
            });
        }
    }
    if let Some(value) = shared {
        diagnostics.push(errors::shared_stage_value(value.at, &value.text, set_name));
    }
}
