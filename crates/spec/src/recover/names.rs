//! Records names and stage relationships left by unread or rejected blocks.

use crate::{
    Position,
    core::check::{
        fields::field_name,
        names::{Block, Form},
        resolve::Resolver,
    },
    problem::{self, BlockId, Key, Problem, ProblemKind, SetName},
    schema::{Schema, SubsetKind},
    written::{Concept, Field, FieldKind, Member, TopLevel},
};

pub(crate) fn reserves(problems: &[Problem], key: &Key) -> bool {
    key.matches(&|key| problems.iter().any(|p| p.declares.contains(key)))
}

pub(crate) fn unbound_fields<'a>(
    resolver: &'a Resolver,
    schema: &'a Schema,
    block: &'a BlockId,
    field: &'a str,
) -> impl Iterator<Item = Key> + 'a {
    // A set with no singular may explain the failed field lookup, but it
    // cannot provide a binding for the subset's member type.
    resolver
        .unbound_parent(block)
        .then_some(&schema.sets)
        .into_iter()
        .flatten()
        .filter(move |set| {
            set.member.is_none()
                && resolver
                    .written_field(&BlockId::Set(SetName::Written(set.name.clone())), field)
                    .is_some()
        })
        .map(|set| Key::MemberOfSet(set.name.clone()))
}

pub(crate) fn supply<'a>(
    concept: &'a Concept,
    blocks: &mut Vec<Block<'a>>,
    resolver: &mut Resolver,
    schema: &Schema,
    problems: &mut Vec<Problem>,
) {
    let mut lost = Lost {
        problems,
        links: Vec::new(),
    };
    for block in blocks.iter() {
        lost.members(
            block.members,
            &block.id,
            block.domain.as_ref(),
            block.rejection,
        );
    }
    for line in &concept.state {
        if let TopLevel::Unrecognized(line) = line
            && let Some(index) = problem::unrecognized(lost.problems, line.text.at)
        {
            let local = BlockId::Local(line.text.at.line);
            let mut has_owner = false;
            for reading in &line.readings {
                if let TopLevel::Declaration(declaration) = reading {
                    let form = Form::of(declaration, resolver, schema);
                    form.declare(&mut lost.problems[index]);
                    lost.members(&line.members, &local, form.domain().as_ref(), Some(index));
                    has_owner = true;
                }
            }
            if has_owner && !line.members.is_empty() {
                blocks.push(Block::local(local, &line.members));
            }
        }
    }
    lost.links.sort_by_key(|(at, _, _, _)| *at);
    for (_, set, qualifier, owner) in lost.links {
        if resolver
            .qualifier(&set, &qualifier)
            .is_some_and(|index| matches!(schema.subsets[index].kind, SubsetKind::Stage { .. }))
        {
            // A checked stage already has a definitive enclosing block.
            continue;
        }
        let stage = BlockId::Subset(set, qualifier);
        if !resolver.would_cycle(&stage, &owner) {
            resolver.link_stage(stage, owner);
        }
    }
}

struct Lost<'a> {
    problems: &'a mut [Problem],
    links: Vec<(Position, crate::problem::SetName, String, BlockId)>,
}

impl Lost<'_> {
    fn members(
        &mut self,
        members: &[Member],
        local: &BlockId,
        owner: Option<&BlockId>,
        rejected: Option<usize>,
    ) {
        for member in members {
            match member {
                Member::Field(field) => {
                    if let Some(index) = rejected {
                        self.field(field, owner, owner, index);
                    }
                    if !field.members.is_empty() {
                        let rejected = rejected.or_else(|| {
                            self.problems.iter().position(|p| {
                                p.at == field.at && matches!(p.what, ProblemKind::SeqFieldBlock)
                            })
                        });
                        self.members(
                            &field.members,
                            &BlockId::Local(field.at.line),
                            None,
                            rejected,
                        );
                    }
                }
                Member::Unrecognized(line) => {
                    let Some(index) = problem::unrecognized(self.problems, line.text.at) else {
                        continue;
                    };
                    for reading in &line.readings {
                        if let Member::Field(field) = reading {
                            self.field(field, Some(local), owner, index);
                        }
                    }
                    self.members(
                        line.block(),
                        &BlockId::Local(line.text.at.line),
                        None,
                        Some(index),
                    );
                }
                _ => {}
            }
        }
    }

    fn field(
        &mut self,
        field: &Field,
        field_scope: Option<&BlockId>,
        owner: Option<&BlockId>,
        index: usize,
    ) {
        let problem = &mut self.problems[index];
        for scope in field_scope
            .into_iter()
            .chain(owner.filter(|owner| Some(*owner) != field_scope))
        {
            problem
                .declares
                .push(Key::Field(scope.clone(), field_name(field)));
        }
        if let FieldKind::Classification { type_name, values } = &field.kind {
            problem
                .declares
                .push(Key::Classification(type_name.text.clone()));
            if let Some(owner @ (BlockId::Set(set) | BlockId::Subset(set, _))) = owner {
                for value in values {
                    problem
                        .declares
                        .push(Key::Qualifier(set.clone(), value.text.clone()));
                    if matches!(owner, BlockId::Subset(..)) {
                        self.links.push((
                            problem.at,
                            set.clone(),
                            value.text.clone(),
                            owner.clone(),
                        ));
                    }
                }
            }
        }
    }
}
