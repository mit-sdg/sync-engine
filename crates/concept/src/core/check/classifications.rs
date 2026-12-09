//! Classification type and stage bindings.

use std::collections::{HashSet, hash_map::Entry};

use crate::{
    problem::ProblemKind::*,
    schema::ClassificationType,
    written::{FieldKind, Member, Name},
};

use super::{
    Check,
    fields::field_name,
    names::{Block, written_fields},
    resolve::BlockId,
};

impl Check<'_> {
    pub(super) fn bind_classifications(&mut self, blocks: &[Block<'_>]) {
        for block in blocks {
            self.resolver.index_fields(&block.id, block.members);
            let BlockId::Set(set) = block.id else {
                continue;
            };
            for field in written_fields(block.members) {
                if let FieldKind::Classification { type_name, values } = &field.kind {
                    let name = field_name(field);
                    let (distinct, _) = distinct_values(values);
                    self.bind_stages(set, &distinct, &type_name.text, &name);
                    let duplicate = self.resolver.duplicate_field(&block.id, field.at, &name);
                    self.export_classification(type_name, values, duplicate);
                }
            }
        }
        self.check_stage_declarations(blocks);
    }

    fn export_classification(&mut self, name: &Name, values: &[Name], duplicate: bool) {
        if let Entry::Vacant(entry) = self.resolver.classifications.entry(name.text.clone()) {
            entry.insert(values.iter().map(|value| value.text.clone()).collect());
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
    }

    // List mistakes do not depend on a readable owner.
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
            && (reference.len() != distinct.len()
                || distinct
                    .iter()
                    .any(|value| !reference.contains(&value.text)))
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
