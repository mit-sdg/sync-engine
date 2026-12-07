//! Checks action and query signatures.

use std::collections::HashSet;

use crate::{
    Position,
    problem::{Problem, ProblemKind::*, ValueTypeSite},
    schema::{Action, Part, Query, Refusal, Type},
    written::{self, Collection, Concept, Count, QueryShape, Text},
};

use super::{Check, fields::part_name};

enum SignatureKind {
    Action,
    Query,
}

impl Check<'_> {
    pub(super) fn check_signatures(&mut self, concept: &Concept) {
        let actions = concept
            .actions
            .iter()
            .map(|action| (action, SignatureKind::Action));
        let queries = concept
            .queries
            .iter()
            .flatten()
            .map(|query| (query, SignatureKind::Query));
        let mut signatures: Vec<_> = actions.chain(queries).collect();
        signatures.sort_by_key(|(signature, _)| signature.name.at);
        let mut names = HashSet::new();
        for (signature, kind) in signatures {
            let name = &signature.name;
            let (shape, parts) = signature
                .outputs
                .as_ref()
                .map_or((QueryShape::One, &[][..]), |out| {
                    (out.shape, out.parts.as_slice())
                });
            let name_problem = if !name.text.starts_with(char::is_lowercase) {
                Some(SignatureNameCase(name.text.clone()).at(name.at))
            } else if !names.insert(&name.text) {
                Some(DuplicateSignature(name.text.clone()).at(name.at))
            } else {
                None
            };
            let (rejection, refusals) = match kind {
                SignatureKind::Action => {
                    if let Some(outputs) = &signature.outputs {
                        if shape != QueryShape::One {
                            self.problems.push(ActionOutputShape.at(outputs.at));
                        } else if parts.is_empty() {
                            self.problems.push(EmptyActionOutputs.at(outputs.at));
                        }
                    }
                    (
                        name_problem,
                        check_refusals(&signature.refusals, self.problems),
                    )
                }
                SignatureKind::Query => {
                    reject_query_refusals(&signature.refusals, self.problems);
                    let rejection = name_problem
                        .or_else(|| parts.is_empty().then(|| QueryNeedsOutputs.at(name.at)));
                    (rejection, Vec::new())
                }
            };
            let retained = rejection.is_none();
            self.problems.extend(rejection);
            let input_site = match kind {
                SignatureKind::Action => ValueTypeSite::ActionInput,
                SignatureKind::Query => ValueTypeSite::QueryInput,
            };
            let inputs = self.check_parts(&signature.inputs, input_site);
            let outputs = self.check_parts(parts, ValueTypeSite::Output);
            if !retained || (matches!(kind, SignatureKind::Query) && outputs.is_empty()) {
                continue;
            }
            // Register types only once the signature has enough parts to keep it.
            let inputs = self.keep_parts(inputs);
            let outputs = self.keep_parts(outputs);
            let name = name.text.clone();
            let prose = prose(&signature.prose);
            match kind {
                SignatureKind::Action => self.schema.actions.push(Action {
                    name,
                    inputs,
                    outputs,
                    refusals,
                    prose,
                }),
                SignatureKind::Query => self.schema.queries.push(Query {
                    name,
                    inputs,
                    shape,
                    outputs,
                    prose,
                }),
            }
        }
    }

    fn check_parts(
        &mut self,
        parts: &[written::Part],
        site: ValueTypeSite,
    ) -> Vec<(Part, Position)> {
        let mut names = HashSet::new();
        let mut checked = Vec::new();
        for part in parts {
            match self.check_part(part) {
                Ok((mut part, at)) if names.insert(part.name.clone()) => {
                    if let Some(ty) = self.check_value_type(part.ty, at, site) {
                        part.ty = ty;
                        checked.push((part, at));
                    }
                }
                Ok((duplicate, _)) => self
                    .problems
                    .push(DuplicatePart(duplicate.name).at(part.at)),
                Err(problem) => self.problems.push(problem),
            }
        }
        checked
    }

    fn keep_parts(&mut self, parts: Vec<(Part, Position)>) -> Vec<Part> {
        parts
            .into_iter()
            .map(|(part, at)| {
                if let Type::Value(name) = &part.ty {
                    self.register_value_type(name, at, false);
                }
                part
            })
            .collect()
    }

    fn check_part(&self, part: &written::Part) -> Result<(Part, Position), Problem> {
        let words = &part.words;
        let word = match words.as_slice() {
            [word] => word,
            [qualifier, member] => {
                return Err(
                    SubsetPartType(qualifier.text.clone(), member.text.clone()).at(qualifier.at)
                );
            }
            _ => return Err(PartTypeWordCount.at(part.at)),
        };
        if part.name.is_none() {
            let collection = match part.count {
                Count::Set => Some(Collection::Set),
                Count::Seq => Some(Collection::Seq),
                Count::One | Count::Optional => None,
            };
            if let Some(collection) = collection {
                return Err(UnnamedPartCollection(collection).at(part.at));
            }
        }
        let ty = self
            .resolve_type_name(&word.text)
            .ok_or_else(|| SingletonPartType(word.text.clone()).at(word.at))?;
        Ok((
            Part {
                name: part_name(part.name.as_ref(), words),
                count: part.count,
                ty,
            },
            word.at,
        ))
    }
}

pub(in crate::core) fn reject_query_refusals(
    refusals: &[written::Refusal],
    problems: &mut Vec<Problem>,
) {
    problems.extend(refusals.iter().map(|refusal| RefusalInQuery.at(refusal.at)));
}

pub(in crate::core) fn check_refusals(
    refusals: &[written::Refusal],
    problems: &mut Vec<Problem>,
) -> Vec<Refusal> {
    let mut names = HashSet::new();
    let mut checked = Vec::new();
    for refusal in refusals {
        let code = &refusal.code;
        if !code.text.starts_with(char::is_uppercase) {
            problems.push(RefusalCodeCase(code.text.clone()).at(code.at));
        } else if !names.insert(&code.text) {
            problems.push(DuplicateRefusal(code.text.clone()).at(code.at));
        } else {
            checked.push(Refusal {
                code: code.text.clone(),
                when: refusal.when.as_ref().map(|when| when.text.clone()),
            });
        }
    }
    checked
}

fn prose(lines: &[Text]) -> Vec<String> {
    lines.iter().map(|line| line.text.clone()).collect()
}
