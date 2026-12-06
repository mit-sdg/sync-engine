//! Collects classification types and binds their stages before fields are checked.

use std::collections::HashSet;

use crate::errors::{self, Diagnostic};
use crate::schema::{ClassificationType, Schema, Subset, SubsetKind};
use crate::written::{Count, FieldKind, Member, Name};

use super::fields::field_name;
use super::names::{Names, Scope};

pub(super) fn collect(names: &Names<'_>, schema: &mut Schema, diagnostics: &mut Vec<Diagnostic>) {
    let mut set_names = vec![HashSet::new(); schema.sets.len()];
    let mut local_names = vec![HashSet::new(); names.blocks.len()];
    let mut declarations = Vec::new();
    for (block_index, block) in names.blocks.iter().enumerate() {
        for (index, &declaration) in block.declarations.iter().enumerate() {
            declarations.push((block_index, block.scope, index, declaration));
        }
    }
    // Sets come first so subsets can see their inherited field names.
    // A repeated declaration stays at its written position within its pass.
    declarations.sort_by_key(|&(_, scope, _, declaration)| {
        (!matches!(scope, Scope::Set(_)), declaration.at)
    });
    for (block_index, scope, index, declaration) in declarations {
        let local = &mut local_names[block_index];
        let inherited = match scope {
            Scope::Subset { set, .. } => Some(&set_names[set]),
            _ => None,
        };
        collect_block(
            &declaration.members,
            Some(scope),
            inherited,
            local,
            schema,
            diagnostics,
        );
        if let Scope::Set(set) = scope
            && index == 0
        {
            // A duplicate set declaration does not add inherited fields.
            set_names[set] = local.clone();
        }
    }
    for block in &names.blocks {
        let declaration = block.declarations[0];
        if let Scope::Subset { subset, .. } = block.scope
            && matches!(schema.subsets[subset].kind, SubsetKind::Stage { .. })
            && declaration.count != Count::Set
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

fn collect_block(
    members: &[Member],
    scope: Option<Scope>,
    inherited: Option<&HashSet<String>>,
    local: &mut HashSet<String>,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for member in members {
        let Member::Field(field) = member else {
            continue;
        };
        let name = field_name(field);
        let inherited_name = inherited.is_some_and(|names| names.contains(&name));
        let duplicate = !local.insert(name) || inherited_name;
        // Keep types and stages available for references. The fields pass reports the duplicate.
        let mut ignored = Vec::new();
        let diagnostics = if duplicate {
            &mut ignored
        } else {
            &mut *diagnostics
        };
        if let FieldKind::Classification { type_name, values } = &field.kind {
            collect_classification(type_name, values, scope, schema, diagnostics);
        } else if !field.members.is_empty() {
            collect_block(
                &field.members,
                None,
                None,
                &mut HashSet::new(),
                schema,
                diagnostics,
            );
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
    for value in values {
        if own_subset.is_some_and(|subset| schema.subsets[subset].qualifier == value.text) {
            diagnostics.push(errors::own_subset_as_stage(
                value.at,
                &value.text,
                &schema.sets[set].name,
            ));
        } else if !bind_stage(set, &value.text, classification, schema) {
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
