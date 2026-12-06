//! Checks fields and uniqueness together, with their written scope.

use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{Field, Schema, Type, Unique};
use crate::written::{self, FieldKind, Member, Name, UniqueLine};

use super::names::{Names, Scope};
use super::warnings;

pub(super) fn check(names: &Names<'_>, schema: &mut Schema, diagnostics: &mut Vec<Diagnostic>) {
    let mut scopes = HashSet::new();
    // Subsets need the written names and resolved fields of their parent sets.
    let blocks: Vec<_> = names
        .blocks
        .iter()
        .filter(|block| scopes.insert(block.scope))
        .collect();
    let sets_without_singular: Vec<_> = blocks
        .iter()
        .filter_map(|block| match block.scope {
            Scope::Set(index) if block.declaration.singular.is_none() => Some(index),
            _ => None,
        })
        .collect();
    let mut set_names = vec![HashSet::new(); schema.sets.len()];
    let mut seen_values = HashSet::new();

    for block in blocks {
        let scope = match block.scope {
            Scope::Set(_) => FieldScope::Local,
            Scope::Singleton(_) => FieldScope::Singleton,
            Scope::Subset { set, .. } => FieldScope::Subset {
                names: &set_names[set],
                fields: &schema.sets[set].fields,
            },
        };
        let mut checker = Checker {
            schema,
            rejected: &names.rejected,
            sets_without_singular: &sets_without_singular,
            seen_values: &mut seen_values,
            diagnostics,
        };
        let checked = checker.check_block(&block.declaration.members, scope);
        match block.scope {
            Scope::Set(set) => {
                set_names[set] = checked.names;
                schema.sets[set].fields = checked.fields;
                schema.sets[set].uniques = checked.uniques;
            }
            Scope::Singleton(index) => schema.singletons[index].fields = checked.fields,
            Scope::Subset { subset, .. } => {
                schema.subsets[subset].fields = checked.fields;
                schema.subsets[subset].uniques = checked.uniques;
            }
        }
    }
}

enum FieldScope<'a> {
    Local,
    Singleton,
    Subset {
        names: &'a HashSet<String>,
        fields: &'a [Field],
    },
}

#[derive(Default)]
struct CheckedBlock {
    names: HashSet<String>,
    fields: Vec<Field>,
    uniques: Vec<Unique>,
}

pub(super) struct Checker<'a> {
    pub(super) schema: &'a Schema,
    pub(super) rejected: &'a [String],
    sets_without_singular: &'a [usize],
    seen_values: &'a mut HashSet<String>,
    pub(super) diagnostics: &'a mut Vec<Diagnostic>,
}

impl Checker<'_> {
    fn check_block(&mut self, members: &[Member], scope: FieldScope<'_>) -> CheckedBlock {
        let mut checked = CheckedBlock::default();
        let mut unique_lines: Vec<&UniqueLine> = Vec::new();
        for member in members {
            let line = match member {
                Member::Field(line) => line,
                Member::Unique(line) => {
                    unique_lines.push(line);
                    continue;
                }
                Member::Rule(_) => continue,
            };
            let name = field_name(line);
            if matches!(scope, FieldScope::Subset { names, .. } if names.contains(&name))
                || !checked.names.insert(name.clone())
            {
                self.diagnostics
                    .push(errors::duplicate_field(line.at, &name));
                continue;
            }
            if let Some(written) = line.name.as_ref().or(field_words(line).first()) {
                warnings::field(written.at, &name, self.diagnostics);
            }
            let ty = self.field_type(line);
            let collection = matches!(line.kind, FieldKind::Collection { .. });
            if line.unique && !collection && matches!(scope, FieldScope::Singleton) {
                self.diagnostics
                    .push(errors::unique_singleton_field(line.at, &name));
            }
            if let Some(ty) = ty {
                if line.unique && !collection && !matches!(scope, FieldScope::Singleton) {
                    checked.uniques.push(Unique {
                        fields: vec![name.clone()],
                    });
                }
                checked.fields.push(Field {
                    name,
                    ty,
                    optional: line.optional && !collection,
                });
            }
        }
        for line in unique_lines {
            self.unique_line(line, &scope, &mut checked);
        }
        checked
    }

    fn field_type(&mut self, line: &written::Field) -> Option<Type> {
        match &line.kind {
            FieldKind::Classification { type_name, .. } => {
                Some(Type::Classification(type_name.text.clone()))
            }
            FieldKind::Value { words } => {
                let ty = self.resolve(words.iter().map(|word| word.text.as_str()), line.at)?;
                self.warn_value_type(line.at, &ty);
                Some(ty)
            }
            FieldKind::Collection {
                collection,
                words,
                singular,
            } => {
                if line.optional {
                    self.diagnostics.push(errors::optional_collection(line.at));
                }
                if line.unique {
                    self.diagnostics.push(errors::unique_collection(line.at));
                }
                let element = self.element(line, words, singular.as_ref());
                if let Some(element) = &element {
                    self.warn_value_type(line.at, element);
                }
                let nested = self.check_block(&line.members, FieldScope::Local);
                Some(Type::Collection {
                    collection: *collection,
                    element: Box::new(element?),
                    fields: nested.fields,
                    uniques: nested.uniques,
                })
            }
        }
    }

    fn warn_value_type(&mut self, at: Position, ty: &Type) {
        if let Type::Value(name) = ty
            && self.seen_values.insert(name.clone())
        {
            warnings::value_type(
                at,
                name,
                self.schema,
                self.sets_without_singular,
                self.diagnostics,
            );
        }
    }

    fn unique_line(&mut self, line: &UniqueLine, scope: &FieldScope<'_>, block: &mut CheckedBlock) {
        let inherited = match scope {
            FieldScope::Singleton => {
                self.diagnostics
                    .push(errors::unique_singleton_line(line.at));
                return;
            }
            FieldScope::Local => &[],
            FieldScope::Subset { fields, .. } => *fields,
        };
        let mut names = HashSet::new();
        let mut fields = Vec::new();
        let mut optional = Vec::new();
        for name in &line.fields {
            if !names.insert(&name.text) {
                self.diagnostics
                    .push(errors::repeated_unique_field(name.at, &name.text));
                continue;
            }
            if let Some(field) = block
                .fields
                .iter()
                .chain(inherited)
                .find(|field| field.name == name.text)
            {
                if matches!(field.ty, Type::Collection { .. }) {
                    self.diagnostics.push(errors::unique_collection(name.at));
                } else {
                    fields.push(name.text.clone());
                    if field.optional {
                        optional.push(name);
                    }
                }
            } else if !block.names.contains(&name.text)
                && !matches!(scope, FieldScope::Subset { names, .. } if names.contains(&name.text))
            {
                self.diagnostics
                    .push(errors::unknown_unique_field(name.at, &name.text));
            }
        }
        // A failed field type still accounts for the name, but cannot be made unique.
        if fields.len() != names.len() {
            return;
        }
        if block.uniques.iter().any(|unique| {
            unique.fields.len() == fields.len()
                && fields.iter().all(|name| unique.fields.contains(name))
        }) {
            self.diagnostics.push(errors::repeated_unique(line.at));
            return;
        }
        block.uniques.push(Unique { fields });
        for name in optional {
            self.diagnostics
                .push(errors::optional_unique_field(name.at, &name.text));
        }
    }
}

fn field_words(field: &written::Field) -> &[Name] {
    match &field.kind {
        FieldKind::Value { words } | FieldKind::Collection { words, .. } => words,
        FieldKind::Classification { type_name, .. } => std::slice::from_ref(type_name),
    }
}

pub(super) fn field_name(field: &written::Field) -> String {
    if let Some(name) = &field.name {
        return name.text.clone();
    }
    let mut name = String::new();
    if let Some((first, rest)) = field_words(field).split_first() {
        let mut letters = first.text.chars();
        name.extend(letters.by_ref().take(1).flat_map(char::to_lowercase));
        name.push_str(letters.as_str());
        for word in rest {
            name.push_str(&word.text);
        }
    }
    name.nfc().collect()
}
