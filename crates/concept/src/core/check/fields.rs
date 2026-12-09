//! Checks fields and their uniqueness rules.

use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;

use crate::Position;
use crate::problem::{ClassificationPlacement, Problem, ProblemKind::*, ValueTypeSite};
use crate::schema::{Field, Type, Unique};
use crate::written::{self, Collection, FieldKind, Member, Name, UniqueLine};

use super::names::Block;
use super::resolve::BlockId;
use super::{Check, warnings::PairField};

impl Check<'_> {
    pub(super) fn check_fields(&mut self, blocks: &[Block<'_>]) {
        let mut pair_fields = Vec::new();
        for block in blocks {
            let kind = if block.declaration.words.len() == 1 && !block.declaration.is_singleton() {
                FieldBlock::TopLevelCollection
            } else if block.declaration.is_singleton() {
                FieldBlock::Singleton
            } else {
                FieldBlock::Collection
            };
            let usage = match block.id {
                BlockId::Local(_) => BlockUse::Discarded,
                _ => BlockUse::Retained(None),
            };
            let mut fields = self.check_block(block.members, &block.id, kind, usage);
            pair_fields.append(&mut fields.pairs);
            match block.id {
                BlockId::Set(set) => {
                    self.schema.sets[set].fields = fields.fields;
                    self.schema.sets[set].uniques = fields.uniques;
                }
                BlockId::Singleton(index) => self.schema.singletons[index].fields = fields.fields,
                BlockId::Subset(_, index) => {
                    self.schema.subsets[index].fields = fields.fields;
                    self.schema.subsets[index].uniques = fields.uniques;
                }
                BlockId::Local(_) => {}
            }
        }
        self.warn_pair_fields(pair_fields);
    }
}

#[derive(Default)]
struct CheckedBlock {
    fields: Vec<Field>,
    uniques: Vec<Unique>,
    pairs: Vec<PairField>,
}

#[derive(PartialEq, Eq)]
enum FieldBlock {
    TopLevelCollection,
    Singleton,
    Collection,
}

#[derive(Clone, Copy)]
enum BlockUse {
    Retained(Option<BlockId>),
    Discarded,
}

impl Check<'_> {
    fn check_block(
        &mut self,
        members: &[Member],
        id: &BlockId,
        kind: FieldBlock,
        usage: BlockUse,
    ) -> CheckedBlock {
        let mut checked = CheckedBlock::default();
        let singleton = kind == FieldBlock::Singleton;
        let classifications_allowed = kind == FieldBlock::TopLevelCollection;
        for member in members {
            let line = match member {
                Member::Field(line) => line,
                Member::Unrecognized(line) => {
                    self.check_unread_block(&line.members);
                    continue;
                }
                _ => continue,
            };
            if let FieldKind::Classification { type_name, .. } = &line.kind
                && !classifications_allowed
            {
                let placement = match id {
                    BlockId::Subset(set, _) => {
                        ClassificationPlacement::Subset(self.schema.sets[*set].name.clone())
                    }
                    _ => ClassificationPlacement::Field(type_name.text.clone()),
                };
                self.problems
                    .push(ClassificationOutsideTopLevelCollection(placement).at(line.at));
                continue;
            }
            let name = field_name(line);
            let duplicate = self.resolver.duplicate_field(id, line.at, &name);
            if duplicate {
                self.problems.push(DuplicateField(name.clone()).at(line.at));
            }
            if let FieldKind::Classification { type_name, values } = &line.kind {
                self.check_classification_list(type_name, values);
            }
            if duplicate {
                self.discard_block(&line.members, line.at);
                continue;
            }
            if let Some(written) = &line.name {
                self.warn_field(written.at, &name);
            }
            let ty = match self.field_type(line, &mut checked, usage) {
                Ok(ty) => ty,
                Err(problem) => {
                    self.problems.push(problem);
                    None
                }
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
                if let BlockUse::Retained(Some(element)) = usage {
                    checked.pairs.push(PairField {
                        element,
                        name: name.clone(),
                        at: line.at,
                    });
                }
                if line.unique && !collection && !singleton {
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
            self.check_block(
                members,
                &BlockId::Local(at.line),
                FieldBlock::Collection,
                BlockUse::Discarded,
            );
        }
    }

    fn field_type(
        &mut self,
        line: &written::Field,
        checked: &mut CheckedBlock,
        usage: BlockUse,
    ) -> Result<Option<Type>, Problem> {
        match &line.kind {
            FieldKind::Classification { type_name, .. } => {
                Ok(Some(Type::Classification(type_name.text.clone())))
            }
            FieldKind::Value { words } => {
                let ty = self.value(line, words)?;
                Ok(self.check_field_type(line, ty, usage))
            }
            FieldKind::Collection {
                collection,
                words,
                singular,
            } => {
                collection_problems(line, singular.as_ref(), self.problems);
                let Some(element) = self
                    .element(line, words, singular.as_ref())?
                    .and_then(|ty| self.check_field_type(line, ty, usage))
                else {
                    return Ok(None);
                };
                let mut nested = CheckedBlock::default();
                if *collection == Collection::Set && matches!(usage, BlockUse::Retained(_)) {
                    nested = self.check_block(
                        &line.members,
                        &BlockId::Local(line.at.line),
                        FieldBlock::Collection,
                        BlockUse::Retained(self.resolver.element_block(&element)),
                    );
                    checked.pairs.append(&mut nested.pairs);
                } else {
                    self.discard_block(&line.members, line.at);
                }
                Ok(Some(Type::Collection {
                    collection: *collection,
                    element: Box::new(element),
                    fields: nested.fields,
                    uniques: nested.uniques,
                }))
            }
        }
    }

    fn check_field_type(
        &mut self,
        line: &written::Field,
        ty: Type,
        usage: BlockUse,
    ) -> Option<Type> {
        let ty = self.check_value_type(ty, line.at, ValueTypeSite::Field)?;
        let Type::Value(name) = &ty else {
            return Some(ty);
        };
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
        if matches!(usage, BlockUse::Retained(_)) {
            self.register_value_type(name, line.at, warned);
        }
        Some(ty)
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
                self.problems
                    .push(UnknownUniqueField(name.text.clone()).at(name.at));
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

fn collection_problems(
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

pub(super) fn field_name(field: &written::Field) -> String {
    let words = match &field.kind {
        FieldKind::Value { words } | FieldKind::Collection { words, .. } => words,
        FieldKind::Classification { type_name, .. } => std::slice::from_ref(type_name),
    };
    part_name(field.name.as_ref(), words)
}

pub(super) fn part_name(written: Option<&Name>, words: &[Name]) -> String {
    if let Some(written) = written {
        return written.text.clone();
    }
    let mut name = String::new();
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
