//! Binds classification types and stages before checking field types.

use std::collections::{HashMap, HashSet};

use crate::{
    Position,
    problem::{BlockId, Key, Problem, ProblemKind::*},
    schema::ClassificationType,
    written::{Collection, Field, FieldKind, Member, Name},
};

use super::{
    Check, SupplyNames,
    fields::{collection_problems, field_name},
    names::{Block, written_fields},
    stages,
};

struct Candidate<'a> {
    field: &'a Field,
    type_name: &'a Name,
    values: Vec<&'a Name>,
    repeated: Option<&'a Name>,
    scope: BlockId,
    containers: Vec<(&'a Field, BlockId)>,
    stage_problems: Vec<Problem>,
}

impl Check<'_> {
    pub(super) fn bind_classifications<'a>(
        &mut self,
        concept: &'a crate::written::Concept,
        blocks: &mut Vec<Block<'a>>,
        supply_names: SupplyNames,
    ) -> HashMap<Position, usize> {
        let mut candidates = Vec::new();
        for block in blocks.iter().filter(|block| block.scope.is_some()) {
            self.members(block.members, &block.id, &mut Vec::new(), &mut candidates);
        }
        if !self.problems.is_empty() {
            // Checked stages take precedence over stage links from unread blocks.
            supply_names(
                concept,
                blocks,
                &mut self.resolver,
                &self.schema,
                self.problems,
            );
        }
        for block in blocks.iter() {
            self.resolver.index_fields(&block.id, block.members);
        }
        let rejected = self.bind_types(candidates);
        self.check_stage_declarations(blocks);
        rejected
    }

    fn members<'a>(
        &mut self,
        members: &'a [Member],
        root: &BlockId,
        containers: &mut Vec<(&'a Field, BlockId)>,
        candidates: &mut Vec<Candidate<'a>>,
    ) {
        let scope = containers
            .last()
            .map_or_else(|| root.clone(), |(field, _)| BlockId::Local(field.at.line));
        for field in written_fields(members) {
            match &field.kind {
                FieldKind::Classification { type_name, values } => {
                    let mut stage_problems = Vec::new();
                    let mut seen = HashSet::new();
                    let mut repeated = None;
                    let mut distinct = Vec::new();
                    for value in values {
                        if seen.insert(&value.text) {
                            distinct.push(value);
                        } else {
                            repeated.get_or_insert(value);
                        }
                    }
                    if containers.is_empty() {
                        stages::bind(
                            root,
                            &distinct,
                            &type_name.text,
                            &field_name(field),
                            self,
                            &mut stage_problems,
                        );
                    }
                    candidates.push(Candidate {
                        field,
                        type_name,
                        values: distinct,
                        repeated,
                        scope: scope.clone(),
                        containers: containers.clone(),
                        stage_problems,
                    });
                }
                FieldKind::Collection {
                    collection: Collection::Set,
                    ..
                } => {
                    containers.push((field, scope.clone()));
                    self.members(&field.members, root, containers, candidates);
                    containers.pop();
                }
                _ => {}
            }
        }
    }

    fn bind_types(&mut self, mut candidates: Vec<Candidate<'_>>) -> HashMap<Position, usize> {
        let mut rejected = HashMap::new();
        loop {
            // Classifications can be referenced forward, including by an enclosing
            // collection. Start with all candidates and remove unbound ones.
            self.resolver.classifications = candidates
                .iter()
                .map(|candidate| candidate.type_name.text.clone())
                .collect();
            let before = candidates.len();
            candidates.retain(|candidate| {
                for (field, scope) in &candidate.containers {
                    if let Some(index) = self.container_problem(field, scope, &mut rejected) {
                        self.problems[index]
                            .declares
                            .push(Key::Classification(candidate.type_name.text.clone()));
                        return false;
                    }
                }
                true
            });
            if before == candidates.len() {
                break;
            }
        }
        for candidate in candidates {
            self.classification(candidate);
        }
        rejected
    }

    fn container_problem(
        &mut self,
        field: &Field,
        scope: &BlockId,
        rejected: &mut HashMap<Position, usize>,
    ) -> Option<usize> {
        if let Some(index) = rejected.get(&field.at) {
            return Some(*index);
        }
        let name = field_name(field);
        let problem = if self.resolver.duplicate_field(scope, field.at, &name) {
            DuplicateField(name).at(field.at)
        } else if let FieldKind::Collection {
            words, singular, ..
        } = &field.kind
        {
            let problem = self.element(field, words, singular.as_ref()).err()?;
            collection_problems(field, singular.as_ref(), self.problems);
            problem
        } else {
            return None;
        };
        let index = problem.emit(self.problems);
        rejected.insert(field.at, index);
        Some(index)
    }

    fn classification(&mut self, candidate: Candidate<'_>) {
        let name = &candidate.type_name.text;
        let values: Vec<_> = candidate
            .values
            .iter()
            .map(|value| value.text.clone())
            .collect();
        // A duplicate field still names a type, but is not itself checked.
        let checked = !self.resolver.duplicate_field(
            &candidate.scope,
            candidate.field.at,
            &field_name(candidate.field),
        );
        if checked {
            if let Some(repeated) = candidate.repeated {
                self.problems.push(
                    RepeatedClassificationValue(name.clone(), repeated.text.clone())
                        .at(repeated.at),
                );
            } else if let [value] = values.as_slice() {
                self.problems.push(
                    SingleClassificationValue(name.clone(), value.clone())
                        .at(candidate.type_name.at),
                );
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
                    .push(ClassificationValuesDiffer(name.clone()).at(candidate.type_name.at));
            }
        } else {
            if checked
                && (self.resolver.members.contains_key(name)
                    || self.resolver.singletons.contains_key(name))
            {
                self.problems
                    .push(ClassificationTypeCollision(name.clone()).at(candidate.type_name.at));
            }
            self.schema.classifications.push(ClassificationType {
                name: name.clone(),
                values,
            });
        }
        if checked {
            self.problems.extend(candidate.stage_problems);
        }
    }
}
