//! Checks fields and uniqueness together, with their written scope.

use std::collections::HashSet;

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{Field, Schema, Type, Unique};
use crate::written::{self, FieldKind, Member, Name, UniqueLine};

use super::names::{Names, Scope};
use super::types::Types;
use super::warnings;

pub(super) fn check(names: &Names<'_>, schema: &mut Schema, diagnostics: &mut Vec<Diagnostic>) {
    let mut scopes = HashSet::new();
    // Subsets need the written names and resolved fields of their parent sets.
    let (parents, subsets): (Vec<_>, Vec<_>) = names
        .blocks
        .iter()
        .filter(|block| scopes.insert(block.scope))
        .partition(|block| !matches!(block.scope, Scope::Subset { .. }));
    let sets_without_singular: Vec<_> = parents
        .iter()
        .filter_map(|block| match block.scope {
            Scope::Set(index) if block.declaration.singular.is_none() => Some(index),
            _ => None,
        })
        .collect();
    let mut set_names = vec![HashSet::new(); schema.sets.len()];
    let mut seen_values = HashSet::new();

    for block in parents.into_iter().chain(subsets) {
        let scope = match block.scope {
            Scope::Set(_) => FieldScope::Local,
            Scope::Singleton(_) => FieldScope::Singleton,
            Scope::Subset { set, .. } => FieldScope::Subset {
                names: &set_names[set],
                fields: &schema.sets[set].fields,
            },
        };
        let mut checker = Checker {
            types: Types {
                schema,
                rejected: &names.rejected,
            },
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

enum PendingUnique<'a> {
    Modifier(String, Position),
    Line(&'a UniqueLine),
}

struct Checker<'a> {
    types: Types<'a>,
    sets_without_singular: &'a [usize],
    seen_values: &'a mut HashSet<String>,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl Checker<'_> {
    fn check_block(&mut self, members: &[Member], scope: FieldScope<'_>) -> CheckedBlock {
        let mut checked = CheckedBlock::default();
        let mut pending = Vec::new();
        for member in members {
            let line = match member {
                Member::Field(line) => line,
                Member::Unique(line) => {
                    pending.push(PendingUnique::Line(line));
                    continue;
                }
                Member::Rule(_) => continue,
            };
            let words = match &line.kind {
                FieldKind::Value { words } | FieldKind::Collection { words, .. } => words,
                FieldKind::Classification { type_name, .. } => std::slice::from_ref(type_name),
            };
            let name = field_name(line.name.as_ref(), words);
            if matches!(scope, FieldScope::Subset { names, .. } if names.contains(&name))
                || !checked.names.insert(name.clone())
            {
                self.diagnostics
                    .push(errors::duplicate_field(line.at, &name));
                continue;
            }
            if let Some(written) = line.name.as_ref().or(words.first()) {
                warnings::field(written.at, &name, self.diagnostics);
            }
            let ty = self.field_type(line);
            let collection = matches!(line.kind, FieldKind::Collection { .. });
            if line.unique && !collection {
                if matches!(scope, FieldScope::Singleton) {
                    self.diagnostics
                        .push(errors::unique_singleton_field(line.at, &name));
                } else if ty.is_some() {
                    pending.push(PendingUnique::Modifier(name.clone(), line.at));
                }
            }
            if let Some(ty) = ty {
                checked.fields.push(Field {
                    name,
                    ty,
                    optional: line.optional && !collection,
                });
            }
        }
        self.check_uniques(pending, scope, &mut checked);
        checked
    }

    fn field_type(&mut self, line: &written::Field) -> Option<Type> {
        match &line.kind {
            FieldKind::Classification { type_name, .. } => {
                Some(Type::Classification(type_name.text.clone()))
            }
            FieldKind::Value { words } => {
                let ty = self.types.resolve(
                    words.iter().map(|word| word.text.as_str()),
                    line.at,
                    self.diagnostics,
                )?;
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
                let element = self
                    .types
                    .element(line, words, singular.as_ref(), self.diagnostics);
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
                self.types.schema,
                self.sets_without_singular,
                self.diagnostics,
            );
        }
    }

    fn check_uniques(
        &mut self,
        pending: Vec<PendingUnique<'_>>,
        scope: FieldScope<'_>,
        block: &mut CheckedBlock,
    ) {
        let inherited = match scope {
            FieldScope::Subset { fields, .. } => fields,
            _ => &[],
        };
        for unique in pending {
            match unique {
                PendingUnique::Modifier(name, at) => {
                    record_unique(vec![name], at, &mut block.uniques, self.diagnostics);
                }
                PendingUnique::Line(line) if matches!(scope, FieldScope::Singleton) => {
                    self.diagnostics
                        .push(errors::unique_singleton_line(line.at));
                }
                PendingUnique::Line(line) => {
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
                    if fields.len() == names.len()
                        && record_unique(fields, line.at, &mut block.uniques, self.diagnostics)
                    {
                        for name in optional {
                            self.diagnostics
                                .push(errors::optional_unique_field(name.at, &name.text));
                        }
                    }
                }
            }
        }
    }
}

fn record_unique(
    fields: Vec<String>,
    at: Position,
    uniques: &mut Vec<Unique>,
    diagnostics: &mut Vec<Diagnostic>,
) -> bool {
    if uniques.iter().any(|unique| {
        unique.fields.len() == fields.len()
            && fields.iter().all(|name| unique.fields.contains(name))
    }) {
        diagnostics.push(errors::repeated_unique(at));
        false
    } else {
        uniques.push(Unique { fields });
        true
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
