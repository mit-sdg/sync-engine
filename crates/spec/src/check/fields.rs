//! Checks fields and uniqueness together, with their written scope.

use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

use crate::errors::{self, Diagnostic, Position};
use crate::schema::{Field, Schema, Type, Unique};
use crate::written::{self, Collection, Count, FieldKind, Member, Name, UniqueLine};

use super::names::{Names, Scope, written_fields};
use super::resolve::{BlockId, FieldBinding, Resolver, SetName};
use super::types::Types;
use super::warnings;

pub(super) fn check(
    names: &Names<'_>,
    resolver: &mut Resolver,
    schema: &mut Schema,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut pair_fields = Vec::new();
    let mut checked = Vec::new();
    let mut unread = HashSet::new();
    let mut order: Vec<_> =
        names
            .blocks
            .iter()
            .chain(names.unread.iter().filter(|block| {
                !block.members.is_empty() && unread.insert(block.declaration.at.line)
            }))
            .enumerate()
            .collect();
    order.sort_by_key(|(_, block)| resolver.ancestors(&block.id()).len());
    for (index, block) in order {
        let mut values = Vec::new();
        let first_pair = pair_fields.len();
        let declaration = block.declaration;
        let singleton = index < names.blocks.len()
            && matches!(declaration.count, Count::One | Count::Optional)
            && declaration.words.len() == 1;
        let fields = Checker {
            schema,
            resolver,
            values: &mut values,
            pair_fields: &mut pair_fields,
            diagnostics,
        }
        .check_block(block.members, &block.id(), singleton, None);
        if let Some(scope) = block.scope {
            checked.push((scope, index, fields, values));
        } else {
            pair_fields.truncate(first_pair);
        }
    }
    // Keep first-use order even when a subset was checked early for inheritance.
    checked.sort_by_key(|(scope, index, ..)| (scope.order(), *index));
    for (scope, _, block, values) in checked {
        for (name, at) in values {
            if !schema.value_types.contains(&name) {
                if let Some(at) = at {
                    warnings::value_type(at, &name, resolver, schema, diagnostics);
                }
                schema.value_types.push(name);
            }
        }
        match scope {
            Scope::Set(set) => {
                schema.sets[set].fields = block.fields;
                schema.sets[set].uniques = block.uniques;
            }
            Scope::Singleton(index) => schema.singletons[index].fields = block.fields,
            Scope::Subset(index) => {
                schema.subsets[index].fields = block.fields;
                schema.subsets[index].uniques = block.uniques;
            }
        }
    }
    warnings::pair_fields(pair_fields, resolver, diagnostics);
}

#[derive(Default)]
struct CheckedBlock {
    fields: Vec<Field>,
    uniques: Vec<Unique>,
}

struct Checker<'a> {
    schema: &'a Schema,
    resolver: &'a mut Resolver,
    diagnostics: &'a mut Vec<Diagnostic>,
    values: &'a mut Vec<(String, Option<Position>)>,
    pair_fields: &'a mut Vec<warnings::PairField>,
}

impl Checker<'_> {
    fn check_block(
        &mut self,
        members: &[Member],
        id: &BlockId,
        singleton: bool,
        element: Option<&BlockId>,
    ) -> CheckedBlock {
        let mut checked = CheckedBlock::default();
        for member in members {
            match member {
                Member::Field(field) => self.resolver.write_field(id, field_name(field), field.at),
                Member::Unrecognized(line) => {
                    for field in written_fields(&line.readings) {
                        self.resolver
                            .fail_field(id, field_name(field), line.text.at);
                    }
                    self.discard_block(unread_field_members(line), line.text.at);
                }
                Member::Unique(_) | Member::Rule(_) => {}
            }
        }
        for line in written_fields(members) {
            let name = field_name(line);
            if self.resolver.written_field(id, &name).found() != Some(line.at)
                || (!matches!(id, BlockId::Local(_))
                    && self.resolver.inherited_field(id, &name).found().is_some())
            {
                self.diagnostics
                    .push(errors::duplicate_field(line.at, &name));
                self.discard_block(&line.members, line.at);
                continue;
            }
            if let Some(written) = &line.name {
                warnings::field(written.at, &name, self.diagnostics);
            }
            let ty = self.field_type(line);
            let collection = matches!(line.kind, FieldKind::Collection { .. });
            if line.unique && !collection && singleton {
                self.diagnostics
                    .push(errors::unique_singleton_field(line.at, &name));
            }
            if let Some(ty) = ty {
                if let Some(element) = element {
                    self.pair_fields.push(warnings::PairField {
                        element: element.clone(),
                        name: name.clone(),
                        at: line.at,
                    });
                }
                if line.unique && !collection {
                    checked.uniques.push(Unique {
                        fields: vec![name.clone()],
                    });
                }
                let field = Field {
                    name,
                    ty,
                    optional: line.optional && !collection,
                };
                self.resolver.bind_field(
                    id,
                    field.name.clone(),
                    FieldBinding {
                        collection,
                        optional: field.optional,
                    },
                );
                checked.fields.push(field);
            } else {
                self.resolver.fail_field(id, name, line.at);
            }
        }
        for member in members {
            if let Member::Unique(line) = member {
                if singleton {
                    self.diagnostics
                        .push(errors::unique_singleton_line(line.at));
                } else {
                    self.unique_line(line, id, &mut checked.uniques);
                }
            }
        }
        checked
    }

    fn discard_block(&mut self, members: &[Member], at: Position) {
        if !members.is_empty() {
            let first_value = self.values.len();
            let first_pair = self.pair_fields.len();
            self.check_block(members, &BlockId::Local(at.line), false, None);
            self.values.truncate(first_value);
            self.pair_fields.truncate(first_pair);
        }
    }

    fn field_type(&mut self, line: &written::Field) -> Option<Type> {
        match &line.kind {
            FieldKind::Classification { type_name, .. } => {
                Some(Type::Classification(type_name.text.clone()))
            }
            FieldKind::Value { words } => {
                let ty = self
                    .types()
                    .resolve_type(words.iter().map(|word| word.text.as_str()), line.at)?;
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
                let Some(element) = self.types().element(line, words, singular.as_ref()) else {
                    self.discard_block(&line.members, line.at);
                    return None;
                };
                self.warn_value_type(line, &element);
                let pair = match &element {
                    Type::Member { set } => Some(BlockId::Set(SetName::Written(set.clone()))),
                    Type::SubsetMember { set, qualifier } => Some(BlockId::Subset(
                        SetName::Written(set.clone()),
                        qualifier.clone(),
                    )),
                    _ => None,
                };
                let nested = if *collection == Collection::Seq {
                    self.discard_block(&line.members, line.at);
                    CheckedBlock::default()
                } else {
                    self.check_block(
                        &line.members,
                        &BlockId::Local(line.at.line),
                        false,
                        pair.as_ref(),
                    )
                };
                Some(Type::Collection {
                    collection: *collection,
                    element: Box::new(element),
                    fields: nested.fields,
                    uniques: nested.uniques,
                })
            }
        }
    }

    fn types(&mut self) -> Types<'_> {
        Types {
            resolver: self.resolver,
            schema: self.schema,
            diagnostics: self.diagnostics,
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
            && self.resolver.sets.get(&plural.text).found().is_none()
        {
            warnings::parameter_plural(line.at, &plural.text, self.schema, self.diagnostics)
        } else {
            false
        };
        self.values
            .push((name.clone(), (!warned).then_some(line.at)));
    }

    fn unique_line(&mut self, line: &UniqueLine, id: &BlockId, uniques: &mut Vec<Unique>) {
        let mut names = HashSet::new();
        let mut fields = Vec::new();
        let mut optional = Vec::new();
        for name in &line.fields {
            if !names.insert(&name.text) {
                self.diagnostics
                    .push(errors::repeated_unique_field(name.at, &name.text));
                continue;
            }
            let binding = self.resolver.field(id, &name.text);
            if let Some((_, field)) = binding.require(self.diagnostics, || {
                errors::unknown_unique_field(name.at, &name.text)
            }) {
                if field.collection {
                    self.diagnostics.push(errors::unique_collection(name.at));
                } else {
                    fields.push(name.text.clone());
                    if field.optional {
                        optional.push(name);
                    }
                }
            }
        }
        // A failed field type accounts for the name but cannot be made unique.
        if fields.len() != names.len() {
            return;
        }
        if uniques.iter().any(|unique| {
            unique.fields.len() == fields.len()
                && fields.iter().all(|name| unique.fields.contains(name))
        }) {
            self.diagnostics.push(errors::repeated_unique(line.at));
            return;
        }
        uniques.push(Unique { fields });
        for name in optional {
            self.diagnostics
                .push(errors::optional_unique_field(name.at, &name.text));
        }
    }
}

pub(super) fn unread_field_members(line: &written::Unrecognized<Member>) -> &[Member] {
    // Without a reading that can own the block, its members are syntax only.
    if written_fields(&line.readings).any(|field| {
        matches!(field.kind, FieldKind::Collection { collection, .. }
            if collection == Collection::Set || field.with)
    }) {
        &line.members
    } else {
        &[]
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
        let mut chars = first.text.chars();
        name.extend(chars.by_ref().take(1).flat_map(char::to_lowercase));
        name.push_str(chars.as_str());
        for word in rest {
            name.push_str(&word.text);
        }
    }
    name.nfc().collect()
}
