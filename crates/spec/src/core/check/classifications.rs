//! Binds classification types and stages before checking field types.

use std::collections::{HashSet, hash_map::Entry};

use crate::{
    problem::ProblemKind::*,
    schema::ClassificationType,
    written::{Collection, FieldKind, Member, Name},
};

use super::{
    Check,
    fields::field_name,
    names::{Block, written_fields},
    resolve::{BlockId, ClassificationBinding},
};

impl Check<'_> {
    pub(super) fn bind_classifications(&mut self, blocks: &[Block<'_>]) {
        // Stage links must be known before checking inherited field names.
        let mut stage_blocks: Vec<_> = blocks
            .iter()
            .filter(|block| matches!(block.id, BlockId::Set(_) | BlockId::Subset(..)))
            .collect();
        stage_blocks.sort_unstable_by_key(|block| block.declaration.at);
        for block in stage_blocks {
            for field in written_fields(block.members) {
                if let FieldKind::Classification { type_name, values } = &field.kind {
                    let (distinct, _) = distinct_values(values);
                    self.bind_stages(block.id, &distinct, &type_name.text, &field_name(field));
                }
            }
        }
        for block in blocks {
            self.resolver.index_fields(&block.id, block.members);
        }
        for block in blocks
            .iter()
            .filter(|block| !matches!(block.id, BlockId::Local(_)))
        {
            self.export_classifications(block.members, &block.id);
        }
        self.check_stage_declarations(blocks);
    }

    fn export_classifications(&mut self, members: &[Member], scope: &BlockId) {
        for field in written_fields(members) {
            let duplicate = self
                .resolver
                .duplicate_field(scope, field.at, &field_name(field));
            match &field.kind {
                FieldKind::Classification { type_name, values } => {
                    // A duplicate classification field still names a type and stages.
                    self.export_classification(type_name, values, duplicate);
                }
                FieldKind::Collection {
                    collection: Collection::Set,
                    words,
                    singular,
                } if !duplicate && !field.members.is_empty() => {
                    // Stage names are already bound. A later classification can
                    // change Value to Classification, but not whether this resolves.
                    if let Ok(Some(_)) = self.element(field, words, singular.as_ref()) {
                        self.export_classifications(&field.members, &BlockId::Local(field.at.line));
                    }
                }
                _ => {}
            }
        }
    }

    fn export_classification(&mut self, name: &Name, values: &[Name], duplicate: bool) {
        let binding = || ClassificationBinding {
            at: name.at,
            values: values.iter().map(|value| value.text.clone()).collect(),
        };
        match self.resolver.classifications.entry(name.text.clone()) {
            Entry::Vacant(entry) => {
                entry.insert(binding());
                if !duplicate
                    && (self.resolver.members.contains_key(&name.text)
                        || self.resolver.singletons.contains_key(&name.text))
                {
                    self.problems
                        .push(ClassificationTypeCollision(name.text.clone()).at(name.at));
                }
                let (distinct, _) = distinct_values(values);
                self.schema.classifications.push(ClassificationType {
                    name: name.text.clone(),
                    values: distinct
                        .into_iter()
                        .map(|value| value.text.clone())
                        .collect(),
                });
            }
            // Diagnostics use the first written definition that exports a type,
            // which need not be first in schema order.
            Entry::Occupied(mut entry) if name.at < entry.get().at => {
                entry.insert(binding());
            }
            _ => {}
        }
    }

    // List mistakes stand on their own even when the block has no readable owner.
    pub(super) fn check_unread_block(&mut self, members: &[Member]) {
        for member in members {
            match member {
                Member::Field(field) => {
                    if let FieldKind::Classification { type_name, values } = &field.kind {
                        self.check_classification_list(type_name, values);
                    }
                    self.check_unread_block(&field.members);
                }
                Member::Unrecognized(line) => self.check_unread_block(&line.members),
                _ => {}
            }
        }
    }

    pub(super) fn check_classification_list(&mut self, type_name: &Name, values: &[Name]) {
        let (distinct, repeated) = distinct_values(values);
        let name = &type_name.text;
        if let Some(reference) = self.resolver.classifications.get(name)
            && (reference.values.len() != distinct.len()
                || distinct
                    .iter()
                    .any(|value| !reference.values.contains(&value.text)))
        {
            self.problems
                .push(ClassificationValuesDiffer(name.clone()).at(type_name.at));
        }
        for value in repeated {
            self.problems
                .push(RepeatedClassificationValue(name.clone(), value.text.clone()).at(value.at));
        }
        if let [value] = values {
            self.problems
                .push(SingleClassificationValue(name.clone(), value.text.clone()).at(type_name.at));
        }
    }
}

fn distinct_values(values: &[Name]) -> (Vec<&Name>, Vec<&Name>) {
    let mut seen = HashSet::new();
    values.iter().partition(|value| seen.insert(&value.text))
}
