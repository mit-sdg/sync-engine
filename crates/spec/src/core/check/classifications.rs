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
        for block in blocks.iter().filter(|block| block.scope.is_some()) {
            for field in written_fields(block.members) {
                if let FieldKind::Classification { type_name, values } = &field.kind {
                    let (distinct, _) = distinct_values(values);
                    let mut problems = Vec::new();
                    stages::bind(
                        &block.id,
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
        for block in blocks.iter().filter(|block| block.scope.is_some()) {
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

    fn classification(&mut self, type_name: &Name, values: &[Name], checked: bool) {
        let name = &type_name.text;
        let (distinct, repeated) = distinct_values(values);
        let values: Vec<_> = distinct
            .into_iter()
            .map(|value| value.text.clone())
            .collect();
        if checked {
            if let Some(repeated) = repeated {
                self.problems.push(
                    RepeatedClassificationValue(name.clone(), repeated.text.clone())
                        .at(repeated.at),
                );
            } else if let [value] = values.as_slice() {
                self.problems
                    .push(SingleClassificationValue(name.clone(), value.clone()).at(type_name.at));
            }
        }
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
