//! Checks fields and uniqueness together, with their written scope.

use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{Field, Schema, Type, Unique};
use crate::written::{self, FieldKind, Member, Name, UniqueLine};

use super::names::{Names, Scope};
use super::warnings;

pub(super) fn check(names: &Names<'_>, schema: &mut Schema, diagnostics: &mut Vec<Diagnostic>) {
    // Subsets need the written names and resolved fields of their parent sets.
    let mut set_names = vec![FieldNames::default(); schema.sets.len()];
    let rejected_fields: HashSet<_> = names
        .rejected
        .iter()
        .map(|word| lowercase_first(word).nfc().collect())
        .collect();
    let mut seen_values = HashSet::new();
    let mut pair_fields = Vec::new();

    for block in &names.blocks {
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
            rejected_fields: &rejected_fields,
            seen_values: &mut seen_values,
            pair_fields: &mut pair_fields,
            diagnostics,
        };
        let mut checked = CheckedBlock::default();
        // A repeated declaration's fields account for names in this block and its subsets.
        for declaration in &block.declarations[1..] {
            checked
                .names
                .rejected
                .extend(
                    declaration
                        .members
                        .iter()
                        .filter_map(|member| match member {
                            Member::Field(field) => Some(field_name(field)),
                            _ => None,
                        }),
                );
        }
        checker.check_block(&block.declarations[0].members, scope, &mut checked);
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
    warnings::pair_fields(pair_fields, schema, diagnostics);
}

enum FieldScope<'a> {
    Local,
    Singleton,
    Pair(&'a str),
    Subset {
        names: &'a FieldNames,
        fields: &'a [Field],
    },
}

#[derive(Default)]
struct CheckedBlock {
    names: FieldNames,
    fields: Vec<Field>,
    uniques: Vec<Unique>,
}

#[derive(Clone, Default)]
struct FieldNames {
    written: HashSet<String>,
    rejected: HashSet<String>,
}

impl FieldNames {
    fn accounts_for(&self, name: &str) -> bool {
        self.written.contains(name) || self.rejected.contains(name)
    }
}

pub(super) struct Checker<'a> {
    pub(super) schema: &'a Schema,
    pub(super) rejected: &'a [String],
    rejected_fields: &'a HashSet<String>,
    seen_values: &'a mut HashSet<String>,
    pair_fields: &'a mut Vec<warnings::PairField>,
    pub(super) diagnostics: &'a mut Vec<Diagnostic>,
}

impl Checker<'_> {
    fn check_block(
        &mut self,
        members: &[Member],
        scope: FieldScope<'_>,
        checked: &mut CheckedBlock,
    ) {
        let mut unique_lines: Vec<&UniqueLine> = Vec::new();
        for member in members {
            let line = match member {
                Member::Field(line) => line,
                Member::Unique(line) => {
                    unique_lines.push(line);
                    continue;
                }
                Member::Rule(_) | Member::Unrecognized(_) => continue,
            };
            let name = field_name(line);
            if matches!(scope, FieldScope::Subset { names, .. } if names.written.contains(&name))
                || !checked.names.written.insert(name.clone())
            {
                self.diagnostics
                    .push(errors::duplicate_field(line.at, &name));
                continue;
            }
            if let Some(written) = &line.name {
                warnings::field(written.at, &name, self.diagnostics);
            }
            let ty = self.field_type(line);
            let collection = matches!(line.kind, FieldKind::Collection { .. });
            if line.unique && !collection && matches!(scope, FieldScope::Singleton) {
                self.diagnostics
                    .push(errors::unique_singleton_field(line.at, &name));
            }
            if let Some(ty) = ty {
                if let FieldScope::Pair(set) = scope {
                    self.pair_fields.push(warnings::PairField {
                        set: set.into(),
                        name: name.clone(),
                        at: line.at,
                    });
                }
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
            self.unique_line(line, &scope, checked);
        }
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
                let scope = match &element {
                    Some(Type::Member { set } | Type::SubsetMember { set, .. }) => {
                        FieldScope::Pair(set)
                    }
                    _ => FieldScope::Local,
                };
                let mut nested = CheckedBlock::default();
                self.check_block(&line.members, scope, &mut nested);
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
            warnings::value_type(at, name, self.schema, self.diagnostics);
        }
    }

    fn unique_line(&mut self, line: &UniqueLine, scope: &FieldScope<'_>, block: &mut CheckedBlock) {
        let inherited = match scope {
            FieldScope::Singleton => {
                self.diagnostics
                    .push(errors::unique_singleton_line(line.at));
                return;
            }
            FieldScope::Local | FieldScope::Pair(_) => &[],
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
            } else if !self.rejected_fields.contains(&name.text)
                && !block.names.accounts_for(&name.text)
                && !matches!(scope, FieldScope::Subset { names, .. } if names.accounts_for(&name.text))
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
        name = lowercase_first(&first.text);
        for word in rest {
            name.push_str(&word.text);
        }
    }
    name.nfc().collect()
}

fn lowercase_first(word: &str) -> String {
    let mut letters = word.chars();
    let mut name: String = letters
        .by_ref()
        .take(1)
        .flat_map(char::to_lowercase)
        .collect();
    name.push_str(letters.as_str());
    name
}
