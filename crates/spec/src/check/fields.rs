//! Checks the names, types, and modifiers of fields in each block.

use std::collections::{BTreeMap, HashSet};

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{Field, Schema, Type, Unique};
use crate::written::{FieldKind, Member, Name};

use super::classifications::Classifications;
use super::names::{Names, Scope};
use super::types::{self, Types};

pub(super) fn check(
    names: &Names<'_>,
    classifications: &Classifications<'_>,
    subsets: &BTreeMap<Position, usize>,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for block in &names.blocks {
        let declaration = block.declaration;
        let subset = subsets.get(&declaration.at).copied();
        let inherited = match block.scope {
            Scope::Subset => {
                let Some(subset) = subset else { continue };
                schema
                    .sets
                    .iter()
                    .position(|set| set.name == schema.subsets[subset].set)
                    .map_or(&[][..], |set| set_members(names, set))
            }
            _ => &[],
        };
        let uniqueness = match block.scope {
            Scope::Singleton(_) => Uniqueness::Singleton,
            _ => Uniqueness::Allowed,
        };
        let types = Types {
            schema,
            names,
            classifications,
        };
        let (fields, uniques) = check_block(
            &declaration.members,
            inherited,
            uniqueness,
            &types,
            diagnostics,
        );
        record_value_types(&fields, &mut schema.value_types);
        match block.scope {
            Scope::Set(set) => {
                schema.sets[set].fields = fields;
                schema.sets[set].uniques = uniques;
            }
            Scope::Singleton(singleton) => schema.singletons[singleton].fields = fields,
            Scope::Subset => {
                if let Some(subset) = subset {
                    schema.subsets[subset].fields = fields;
                    schema.subsets[subset].uniques = uniques;
                }
            }
        }
    }
}

pub(super) fn set_members<'a>(names: &Names<'a>, set: usize) -> &'a [Member] {
    names
        .blocks
        .iter()
        .find_map(|block| match block.scope {
            Scope::Set(index) if index == set => Some(block.declaration.members.as_slice()),
            _ => None,
        })
        .unwrap_or_default()
}

pub(super) fn name(member: &Member) -> Option<String> {
    match member {
        Member::Classification(line) => Some(field_name(
            line.name.as_ref(),
            std::slice::from_ref(&line.type_name),
        )),
        Member::Field(field) => {
            let (FieldKind::Value { words } | FieldKind::Collection { words, .. }) = &field.kind;
            Some(field_name(field.name.as_ref(), words))
        }
        _ => None,
    }
}

fn field_name(written: Option<&Name>, words: &[Name]) -> String {
    if let Some(name) = written {
        return name.text.clone();
    }
    let mut name = String::new();
    if let Some((first, rest)) = words.split_first() {
        let mut letters = first.text.chars();
        name.extend(letters.by_ref().take(1).flat_map(char::to_lowercase));
        name.push_str(letters.as_str());
        for word in rest {
            name.push_str(&word.text);
        }
    }
    name
}

enum Uniqueness {
    Allowed,
    Singleton,
}

fn check_block(
    members: &[Member],
    inherited: &[Member],
    uniqueness: Uniqueness,
    types: &Types<'_, '_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> (Vec<Field>, Vec<Unique>) {
    let mut names: HashSet<_> = inherited.iter().filter_map(name).collect();
    let mut fields = Vec::new();
    let mut uniques = Vec::new();
    for member in members {
        let Some(name) = name(member) else { continue };
        let (at, optional, unique) = match member {
            Member::Field(line) => (line.at, line.optional, line.unique),
            Member::Classification(line) => (line.at, line.optional, line.unique),
            _ => continue,
        };
        if !names.insert(name.clone()) {
            diagnostics.push(errors::duplicate_field(at, &name));
            continue;
        }
        let field_type = match member {
            Member::Classification(line) => {
                if types.classifications.rejected_fields.contains(&at) {
                    None
                } else {
                    Some(Type::Classification(line.type_name.text.clone()))
                }
            }
            Member::Field(line) => type_of(line, types, diagnostics),
            _ => None,
        };
        let collection = matches!(member, Member::Field(line) if matches!(line.kind, FieldKind::Collection { .. }));
        if unique && !collection && matches!(uniqueness, Uniqueness::Singleton) {
            diagnostics.push(errors::unique_singleton_field(at, &name));
        }
        let Some(ty) = field_type else { continue };
        if unique && !collection && matches!(uniqueness, Uniqueness::Allowed) {
            uniques.push(Unique {
                fields: vec![name.clone()],
            });
        }
        fields.push(Field {
            name,
            ty,
            optional: optional && !collection,
        });
    }
    (fields, uniques)
}

fn type_of(
    line: &crate::written::Field,
    types: &Types<'_, '_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Type> {
    match &line.kind {
        FieldKind::Value { words } => types.resolve(
            words.iter().map(|word| word.text.as_str()),
            line.at,
            diagnostics,
        ),
        FieldKind::Collection {
            collection,
            words,
            singular,
        } => {
            if line.optional {
                diagnostics.push(errors::optional_collection(line.at));
            }
            if line.unique {
                diagnostics.push(errors::unique_collection(line.at));
            }
            let element = types::element(line, words, singular.as_ref(), types, diagnostics);
            let (fields, uniques) =
                check_block(&line.members, &[], Uniqueness::Allowed, types, diagnostics);
            Some(Type::Collection {
                collection: *collection,
                element: Box::new(element?),
                fields,
                uniques,
            })
        }
    }
}

fn record_value_types(fields: &[Field], values: &mut Vec<String>) {
    for field in fields {
        record_value_type(&field.ty, values);
    }
}

fn record_value_type(ty: &Type, values: &mut Vec<String>) {
    match ty {
        Type::Value(name) if !values.contains(name) => values.push(name.clone()),
        Type::Collection {
            element, fields, ..
        } => {
            record_value_type(element, values);
            record_value_types(fields, values);
        }
        _ => {}
    }
}
