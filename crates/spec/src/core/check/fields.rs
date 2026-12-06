//! Checks fields and uniqueness together, with their written scope.

use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

use crate::Position;
use crate::problem::{BlockId, Key, Problem, ProblemKind::*, SetName};
use crate::recover;
use crate::schema::{Field, Type, Unique};
use crate::written::{self, Collection, FieldKind, Member, Name, UniqueLine};

use super::names::{Block, Scope, written_fields};
use super::resolve::FieldBinding;
use super::{Check, warnings::PairField};

impl Check<'_> {
    pub(super) fn check_fields(&mut self, blocks: &[Block<'_>]) {
        let mut pair_fields = Vec::new();
        let mut checked: Vec<_> = blocks.iter().map(|_| None).collect();
        let mut order: Vec<_> = blocks.iter().enumerate().collect();
        order.sort_by_key(|(_, block)| self.resolver.ancestors(&block.id).len());
        for (index, block) in order {
            let singleton = block
                .declaration
                .is_some_and(written::Declaration::is_singleton);
            let mut fields = self.check_block(block.members, &block.id, singleton, None);
            if let Some(scope) = block.scope {
                pair_fields.append(&mut fields.pairs);
                checked[index] = Some((scope, fields));
            }
        }
        // Keep first-use order even when a subset was checked early for inheritance.
        for (scope, block) in checked.into_iter().flatten() {
            for (name, at) in block.values {
                if !self.schema.value_types.contains(&name) {
                    if let Some(at) = at {
                        self.warn_value_type(at, &name);
                    }
                    self.schema.value_types.push(name);
                }
            }
            match scope {
                Scope::Set(set) => {
                    self.schema.sets[set].fields = block.fields;
                    self.schema.sets[set].uniques = block.uniques;
                }
                Scope::Singleton(index) => self.schema.singletons[index].fields = block.fields,
                Scope::Subset(index) => {
                    self.schema.subsets[index].fields = block.fields;
                    self.schema.subsets[index].uniques = block.uniques;
                }
            }
        }
        self.warn_pair_fields(pair_fields);
    }
}

#[derive(Default)]
struct CheckedBlock {
    fields: Vec<Field>,
    uniques: Vec<Unique>,
    values: Vec<(String, Option<Position>)>,
    pairs: Vec<PairField>,
}

impl Check<'_> {
    fn check_block(
        &mut self,
        members: &[Member],
        id: &BlockId,
        singleton: bool,
        element: Option<&BlockId>,
    ) -> CheckedBlock {
        let mut checked = CheckedBlock::default();
        for member in members {
            if let Member::Unrecognized(line) = member {
                self.discard_block(line.block(), line.text.at);
            }
        }
        for line in written_fields(members) {
            let name = field_name(line);
            if self.resolver.duplicate_field(id, line.at, &name) {
                if !self.rejected.contains_key(&line.at) {
                    self.problems.push(DuplicateField(name).at(line.at));
                }
                self.discard_block(&line.members, line.at);
                continue;
            }
            if let Some(written) = &line.name {
                self.warn_field(written.at, &name);
            }
            let ty = if let Some(&index) = self.rejected.get(&line.at) {
                self.problems[index]
                    .declares
                    .push(Key::Field(id.clone(), name.clone()));
                None
            } else {
                self.field_type(line, &mut checked)
                    .map_err(|mut problem| {
                        problem.declares.push(Key::Field(id.clone(), name.clone()));
                        self.problems.push(problem);
                    })
                    .ok()
            };
            if ty.is_none() {
                self.discard_block(&line.members, line.at);
            }
            let collection = matches!(line.kind, FieldKind::Collection { .. });
            if line.unique && !collection && singleton {
                self.problems
                    .push(UniqueSingletonField(name.to_owned()).at(line.at));
            }
            if let Some(ty) = ty {
                if let Some(element) = element {
                    checked.pairs.push(PairField {
                        element: element.clone(),
                        name: name.clone(),
                        at: line.at,
                    });
                }
                if line.unique && !collection && !singleton {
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
                    &field.name,
                    FieldBinding {
                        collection,
                        optional: field.optional,
                    },
                );
                checked.fields.push(field);
            }
        }
        for member in members {
            if let Member::Unique(line) = member {
                if singleton {
                    self.problems.push(UniqueSingletonLine.at(line.at));
                } else {
                    self.unique_line(line, id, &mut checked.uniques);
                }
            }
        }
        checked
    }

    fn discard_block(&mut self, members: &[Member], at: Position) {
        if !members.is_empty() {
            self.check_block(members, &BlockId::Local(at.line), false, None);
        }
    }

    fn field_type(
        &mut self,
        line: &written::Field,
        checked: &mut CheckedBlock,
    ) -> Result<Type, Problem> {
        match &line.kind {
            FieldKind::Classification { type_name, .. } => {
                Ok(Type::Classification(type_name.text.clone()))
            }
            FieldKind::Value { words } => {
                let ty = self.value(line, words)?;
                self.note_value(line, &ty, checked);
                Ok(ty)
            }
            FieldKind::Collection {
                collection,
                words,
                singular,
            } => {
                collection_problems(line, singular.as_ref(), self.problems);
                let element = self.element(line, words, singular.as_ref())?;
                self.note_value(line, &element, checked);
                let pair = match &element {
                    Type::Member { set } => Some(BlockId::Set(SetName::Written(set.clone()))),
                    Type::SubsetMember { set, qualifier } => Some(BlockId::Subset(
                        SetName::Written(set.clone()),
                        qualifier.clone(),
                    )),
                    _ => None,
                };
                let mut nested = CheckedBlock::default();
                if *collection == Collection::Seq {
                    self.discard_block(&line.members, line.at);
                } else {
                    nested = self.check_block(
                        &line.members,
                        &BlockId::Local(line.at.line),
                        false,
                        pair.as_ref(),
                    );
                    checked.values.append(&mut nested.values);
                    checked.pairs.append(&mut nested.pairs);
                }
                Ok(Type::Collection {
                    collection: *collection,
                    element: Box::new(element),
                    fields: nested.fields,
                    uniques: nested.uniques,
                })
            }
        }
    }

    fn note_value(&mut self, line: &written::Field, ty: &Type, checked: &mut CheckedBlock) {
        let Type::Value(name) = ty else { return };
        let warned = if let FieldKind::Collection {
            words,
            singular: None,
            ..
        } = &line.kind
            && line.name.is_none()
            && let [plural] = words.as_slice()
            && !self.resolver.sets.contains_key(&plural.text)
        {
            self.warn_parameter_plural(line.at, &plural.text)
        } else {
            false
        };
        checked
            .values
            .push((name.clone(), (!warned).then_some(line.at)));
    }

    fn unique_line(&mut self, line: &UniqueLine, id: &BlockId, uniques: &mut Vec<Unique>) {
        let mut names = HashSet::new();
        let mut fields = Vec::new();
        let mut optional = Vec::new();
        for name in &line.fields {
            if !names.insert(&name.text) {
                self.problems
                    .push(RepeatedUniqueField((name.text).to_owned()).at(name.at));
                continue;
            }
            if let Some((_, field)) = self.resolver.field(id, &name.text) {
                if field.collection {
                    self.problems.push(UniqueCollection.at(name.at));
                } else {
                    fields.push(name.text.clone());
                    if field.optional {
                        optional.push(name);
                    }
                }
            } else {
                let scopes = std::iter::once(id.clone()).chain(self.resolver.ancestors(id));
                let key = Key::Any(
                    scopes
                        .map(|owner| Key::Field(owner, name.text.clone()))
                        .chain(recover::names::unbound_fields(
                            &self.resolver,
                            &self.schema,
                            id,
                            &name.text,
                        ))
                        .collect(),
                );
                self.problems.push(
                    UnknownUniqueField(name.text.clone())
                        .at(name.at)
                        .needing(key),
                );
            }
        }
        if fields.len() != names.len() {
            return;
        }
        if uniques.iter().any(|unique| {
            unique.fields.len() == fields.len()
                && fields.iter().all(|name| unique.fields.contains(name))
        }) {
            self.problems.push(RepeatedUnique.at(line.at));
            return;
        }
        uniques.push(Unique { fields });
        for name in optional {
            self.problems
                .push(OptionalUniqueField((name.text).to_owned()).at(name.at));
        }
    }
}

pub(super) fn collection_problems(
    field: &written::Field,
    singular: Option<&Name>,
    problems: &mut Vec<Problem>,
) {
    if field.optional {
        problems.push(OptionalCollection.at(field.at));
    }
    if field.unique {
        problems.push(UniqueCollection.at(field.at));
    }
    if field.name.is_some()
        && let Some(singular) = singular
    {
        problems.push(NamedCollectionSingular.at(singular.at));
    }
}

pub(crate) fn field_name(field: &written::Field) -> String {
    if let Some(name) = &field.name {
        return name.text.clone();
    }
    let mut name = String::new();
    let words = match &field.kind {
        FieldKind::Value { words } | FieldKind::Collection { words, .. } => words,
        FieldKind::Classification { type_name, .. } => std::slice::from_ref(type_name),
    };
    if let Some((first, rest)) = words.split_first() {
        let mut chars = first.text.chars();
        name.extend(chars.by_ref().take(1).flat_map(char::to_lowercase));
        name.push_str(chars.as_str());
        for word in rest {
            name.push_str(&word.text);
        }
    }
    name.nfc().collect()
}
