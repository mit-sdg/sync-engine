//! Collects classification types and binds their stages before fields are checked.

use std::collections::{HashMap, HashSet};

use crate::errors::{self, Diagnostic};
use crate::schema::{ClassificationType, Schema, Subset, SubsetKind};
use crate::written::{Count, FieldKind, Member, Name};

use super::fields::field_name;
use super::names::{Names, Scope};

pub(super) fn collect(names: &Names<'_>, schema: &mut Schema, diagnostics: &mut Vec<Diagnostic>) {
    let mut collected = HashMap::new();
    let mut set_names = vec![None; schema.sets.len()];
    // Sets come first so subsets can see their inherited field names.
    for block in &names.blocks {
        let (set, inherited) = match block.scope {
            Scope::Set(set) => (Some(set), None),
            Scope::Subset { set, .. } => (Some(set), set_names[set].as_ref()),
            Scope::Singleton(_) => (None, None),
        };
        let local = collected.entry(block.scope).or_default();
        collect_block(
            &block.declaration.members,
            set,
            inherited,
            local,
            schema,
            diagnostics,
        );
        if let Scope::Set(set) = block.scope {
            // A duplicate set declaration does not add inherited fields.
            set_names[set].get_or_insert_with(|| local.clone());
        }
    }
    let mut declared = HashSet::new();
    for block in &names.blocks {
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
    set: Option<usize>,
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
        if let FieldKind::Classification { type_name, values } = &field.kind {
            // Keep types and stages available for references. The fields pass reports the duplicate.
            let mut ignored = Vec::new();
            let diagnostics = if duplicate {
                &mut ignored
            } else {
                &mut *diagnostics
            };
            collect_classification(type_name, values, set, schema, diagnostics);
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
    set: Option<usize>,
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
    if let Some(set) = set {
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
