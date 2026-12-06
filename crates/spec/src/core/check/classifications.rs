//! Binds classification types and stages before checking field types.

use std::collections::{HashMap, HashSet};

use crate::{
    problem::{Problem, ProblemKind::*},
    schema::ClassificationType,
    written::{Collection, FieldKind, Member, Name},
};

use super::{
    Check,
    fields::field_name,
    names::{Block, written_fields},
    resolve::BlockId,
    stages,
};

impl Check<'_> {
    pub(super) fn bind_classifications(&mut self, blocks: &[Block<'_>]) {
        // Stage links must be known before checking inherited field names.
        let mut stage_problems = HashMap::new();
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
                    let mut problems = Vec::new();
                    stages::bind(
                        block.id,
                        &distinct,
                        &type_name.text,
                        &field_name(field),
                        self,
                        &mut problems,
                    );
                    if !problems.is_empty() {
                        stage_problems.insert(field.at, problems);
                    }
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
            self.classifications(block.members, &block.id, &mut stage_problems);
        }
        self.check_stage_declarations(blocks);
    }

    fn classifications(
        &mut self,
        members: &[Member],
        scope: &BlockId,
        stage_problems: &mut HashMap<crate::Position, Vec<Problem>>,
    ) {
        for field in written_fields(members) {
            let duplicate = self
                .resolver
                .duplicate_field(scope, field.at, &field_name(field));
            match &field.kind {
                FieldKind::Classification { type_name, values } => {
                    // A duplicate field still names a type, but is not itself checked.
                    self.classification(type_name, values, !duplicate);
                    if !duplicate {
                        self.problems
                            .extend(stage_problems.remove(&field.at).into_iter().flatten());
                    }
                }
                FieldKind::Collection {
                    collection: Collection::Set,
                    ..
                } if !duplicate => {
                    self.classifications(
                        &field.members,
                        &BlockId::Local(field.at.line),
                        stage_problems,
                    );
                }
                _ => {}
            }
        }
    }

    fn check_classification_list(
        &mut self,
        type_name: &Name,
        distinct: &[&Name],
        repeated: Option<&Name>,
    ) {
        let name = &type_name.text;
        if let Some(repeated) = repeated {
            self.problems.push(
                RepeatedClassificationValue(name.clone(), repeated.text.clone()).at(repeated.at),
            );
        } else if let [value] = distinct {
            self.problems
                .push(SingleClassificationValue(name.clone(), value.text.clone()).at(type_name.at));
        }
    }

    pub(super) fn check_rejected_classification(&mut self, type_name: &Name, values: &[Name]) {
        let (distinct, repeated) = distinct_values(values);
        self.check_classification_list(type_name, &distinct, repeated);
    }

    fn classification(&mut self, type_name: &Name, values: &[Name], checked: bool) {
        let name = &type_name.text;
        let (distinct, repeated) = distinct_values(values);
        if checked {
            self.check_classification_list(type_name, &distinct, repeated);
        }
        let values: Vec<_> = distinct
            .into_iter()
            .map(|value| value.text.clone())
            .collect();
        if let Some(known) = self
            .schema
            .classifications
            .iter()
            .find(|known| known.name == *name)
        {
            if checked
                && (known.values.len() != values.len()
                    || !known.values.iter().all(|value| values.contains(value)))
            {
                self.problems
                    .push(ClassificationValuesDiffer(name.clone()).at(type_name.at));
            }
        } else {
            if checked
                && (self.resolver.members.contains_key(name)
                    || self.resolver.singletons.contains_key(name))
            {
                self.problems
                    .push(ClassificationTypeCollision(name.clone()).at(type_name.at));
            }
            self.resolver.classifications.insert(name.clone());
            self.schema.classifications.push(ClassificationType {
                name: name.clone(),
                values,
            });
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
