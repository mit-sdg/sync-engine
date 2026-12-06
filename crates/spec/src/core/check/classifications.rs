//! Binds classification types and stages before checking field types.

use std::collections::{HashMap, HashSet, hash_map::Entry};

use crate::{
    problem::ProblemKind::*,
    schema::ClassificationType,
    written::{Collection, FieldKind, Member, Name},
};

use super::{
    Check,
    fields::field_name,
    names::{Block, written_fields},
    resolve::BlockId,
};

impl Check<'_> {
    pub(super) fn bind_classifications(&mut self, blocks: &[Block<'_>]) {
        // Stage links must be known before checking inherited field names.
        let mut stage_blocks: Vec<_> = blocks
            .iter()
            .filter_map(|block| match block.id {
                BlockId::Set(_) | BlockId::Subset(..) => Some((block.declaration?.at, block)),
                _ => None,
            })
            .collect();
        stage_blocks.sort_unstable_by_key(|(at, _)| *at);
        for (_, block) in stage_blocks {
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
        let mut declarations = Vec::new();
        for block in blocks
            .iter()
            .filter(|block| !matches!(block.id, BlockId::Local(_)))
        {
            self.classifications(block.members, &block.id, &mut declarations);
        }
        // The first written definition is the reference for diagnostics, not
        // necessarily the first one in the schema's block order.
        declarations.sort_unstable_by_key(|(name, _, _)| name.at);
        let mut first_values = HashMap::new();
        for (name, values, duplicate) in declarations {
            let values: HashSet<_> = values.iter().map(|value| value.text.as_str()).collect();
            match first_values.entry(name.text.as_str()) {
                Entry::Vacant(entry) => {
                    entry.insert(values);
                }
                Entry::Occupied(entry) if !duplicate && *entry.get() != values => {
                    self.problems
                        .push(ClassificationValuesDiffer(name.text.clone()).at(name.at));
                }
                _ => {}
            }
        }
        self.check_stage_declarations(blocks);
    }

    fn classifications<'a>(
        &mut self,
        members: &'a [Member],
        scope: &BlockId,
        declarations: &mut Vec<(&'a Name, &'a [Name], bool)>,
    ) {
        for field in written_fields(members) {
            let duplicate = self
                .resolver
                .duplicate_field(scope, field.at, &field_name(field));
            match &field.kind {
                FieldKind::Classification { type_name, values } => {
                    // A duplicate field still names a type and stages.
                    declarations.push((type_name, values, duplicate));
                    let name = &type_name.text;
                    if self.resolver.classifications.insert(name.clone()) {
                        if !duplicate
                            && (self.resolver.members.contains_key(name)
                                || self.resolver.singletons.contains_key(name))
                        {
                            self.problems
                                .push(ClassificationTypeCollision(name.clone()).at(type_name.at));
                        }
                        let (distinct, _) = distinct_values(values);
                        self.schema.classifications.push(ClassificationType {
                            name: name.clone(),
                            values: distinct
                                .into_iter()
                                .map(|value| value.text.clone())
                                .collect(),
                        });
                    }
                }
                FieldKind::Collection {
                    collection: Collection::Set,
                    ..
                } if !duplicate => {
                    self.classifications(
                        &field.members,
                        &BlockId::Local(field.at.line),
                        declarations,
                    );
                }
                _ => {}
            }
        }
    }

    pub(super) fn check_classification_list(&mut self, type_name: &Name, values: &[Name]) {
        let (distinct, repeated) = distinct_values(values);
        let name = &type_name.text;
        if let Some(repeated) = repeated {
            self.problems.push(
                RepeatedClassificationValue(name.clone(), repeated.text.clone()).at(repeated.at),
            );
        } else if let [value] = distinct.as_slice() {
            self.problems
                .push(SingleClassificationValue(name.clone(), value.text.clone()).at(type_name.at));
        }
    }
}

fn distinct_values(values: &[Name]) -> (Vec<&Name>, Option<&Name>) {
    let mut seen = HashSet::new();
    let mut distinct = Vec::new();
    let mut repeated = None;
    for value in values {
        if seen.insert(&value.text) {
            distinct.push(value);
        } else {
            repeated.get_or_insert(value);
        }
    }
    (distinct, repeated)
}
