//! Checks fields and uniqueness together, with their written scope.

use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{Field, Schema, Type, Unique};
use crate::written::{self, FieldKind, Member, Name, UniqueLine};

use super::names::{Names, Scope, written_fields};
use super::warnings;

pub(super) fn check(names: &Names<'_>, schema: &mut Schema, diagnostics: &mut Vec<Diagnostic>) {
    let rejected_fields: HashSet<_> = names
        .rejected
        .iter()
        .map(|word| lowercase_first(word).nfc().collect())
        .collect();
    let mut pair_fields = Vec::new();
    let mut blocks: Vec<_> = names
        .blocks
        .iter()
        .map(|_| CheckedBlock::default())
        .collect();
    let mut values = vec![Vec::new(); blocks.len()];
    let mut order: Vec<_> = (0..blocks.len()).collect();
    order.sort_by_key(|&index| {
        let scope = names.blocks[index].scope;
        (scope.order(), scope.ancestors(schema).count())
    });
    for index in order {
        let block = &names.blocks[index];
        let inherited: Vec<_> = block
            .scope
            .ancestors(schema)
            .filter_map(|scope| {
                names
                    .blocks
                    .iter()
                    .position(|block| block.scope == scope)
                    .map(|index| &blocks[index])
            })
            .collect();
        let scope = match block.scope {
            Scope::Singleton(_) => FieldScope::Singleton,
            _ => FieldScope::Local(&inherited),
        };
        let mut checked = CheckedBlock::default();
        checked.rejected.extend(
            block.declarations[1..]
                .iter()
                .flat_map(|declaration| written_fields(&declaration.members))
                .map(field_name),
        );
        Checker {
            schema,
            rejected: &names.rejected,
            rejected_fields: &rejected_fields,
            values: &mut values[index],
            pair_fields: &mut pair_fields,
            diagnostics,
        }
        .check_block(&block.declarations[0].members, scope, &mut checked);
        blocks[index] = checked;
    }
    // Keep first-use order in the schema even when a subset was checked early
    // because another block inherits from it.
    let mut order: Vec<_> = names.blocks.iter().zip(blocks).zip(values).collect();
    order.sort_by_key(|((block, _), _)| block.scope.order());
    for ((block, checked), values) in order {
        for (name, at) in values {
            if !schema.value_types.contains(&name) {
                if let Some(at) = at {
                    warnings::value_type(at, &name, schema, diagnostics);
                }
                schema.value_types.push(name);
            }
        }
        match block.scope {
            Scope::Set(set) => {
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
    Local(&'a [&'a CheckedBlock]),
    Singleton,
    Pair(&'a str),
}

impl<'a> FieldScope<'a> {
    fn inherited(&self) -> &'a [&'a CheckedBlock] {
        match self {
            Self::Local(inherited) => inherited,
            _ => &[],
        }
    }
}

#[derive(Default)]
struct CheckedBlock {
    fields: Vec<Field>,
    uniques: Vec<Unique>,
    written: HashSet<String>,
    rejected: HashSet<String>,
}

impl CheckedBlock {
    fn accounts_for(&self, name: &str) -> bool {
        self.written.contains(name) || self.rejected.contains(name)
    }
}

pub(super) struct Checker<'a> {
    pub(super) schema: &'a Schema,
    pub(super) rejected: &'a [String],
    rejected_fields: &'a HashSet<String>,
    values: &'a mut Vec<(String, Option<Position>)>,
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
            if scope
                .inherited()
                .iter()
                .any(|block| block.written.contains(&name))
                || !checked.written.insert(name.clone())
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
                if line.unique && !collection {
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
                self.warn_value_type(line, &ty);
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
                    self.warn_value_type(line, element);
                }
                let scope = match &element {
                    Some(Type::Member { set } | Type::SubsetMember { set, .. }) => {
                        FieldScope::Pair(set)
                    }
                    _ => FieldScope::Local(&[]),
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

    fn warn_value_type(&mut self, line: &written::Field, ty: &Type) {
        let Type::Value(name) = ty else { return };
        let warned = if let FieldKind::Collection {
            words,
            singular: None,
            ..
        } = &line.kind
            && line.name.is_none()
            && let [plural] = words.as_slice()
            && !self.schema.sets.iter().any(|set| set.name == plural.text)
        {
            warnings::parameter_plural(line.at, &plural.text, self.schema, self.diagnostics)
        } else {
            false
        };
        self.values
            .push((name.clone(), (!warned).then_some(line.at)));
    }

    fn unique_line(&mut self, line: &UniqueLine, scope: &FieldScope<'_>, block: &mut CheckedBlock) {
        if matches!(scope, FieldScope::Singleton) {
            self.diagnostics
                .push(errors::unique_singleton_line(line.at));
            return;
        }
        let inherited = scope.inherited();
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
                .chain(inherited.iter().flat_map(|block| &block.fields))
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
                && !block.accounts_for(&name.text)
                && !inherited.iter().any(|block| block.accounts_for(&name.text))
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
