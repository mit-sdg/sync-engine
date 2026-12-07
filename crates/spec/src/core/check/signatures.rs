//! Checks action and query signatures.

use std::collections::HashSet;

use crate::{
    problem::{Problem, ProblemKind::*},
    schema::{Action, Part, Query, Refusal, Type},
    written::{self, Collection, Concept, Count, Text},
};

use super::{Check, fields::part_name};

enum Signature<'a> {
    Action(&'a written::Action),
    Query(&'a written::Query),
}

impl Check<'_> {
    pub(super) fn check_signatures(&mut self, concept: &Concept) {
        let actions = concept
            .actions
            .iter()
            .map(|action| (&action.name, Signature::Action(action)));
        let queries = concept
            .queries
            .iter()
            .flatten()
            .map(|query| (&query.name, Signature::Query(query)));
        let mut signatures: Vec<_> = actions.chain(queries).collect();
        signatures.sort_by_key(|(name, _)| name.at);
        let mut names = HashSet::new();
        for (name, signature) in signatures {
            let retained = if !name.text.starts_with(char::is_lowercase) {
                self.problems
                    .push(SignatureNameCase(name.text.clone()).at(name.at));
                false
            } else if !names.insert(&name.text) {
                self.problems
                    .push(DuplicateSignature(name.text.clone()).at(name.at));
                false
            } else {
                true
            };
            match signature {
                Signature::Action(action) => {
                    let inputs = self.check_parts(&action.inputs);
                    let outputs = self.check_parts(&action.outputs);
                    let refusals = check_refusals(&action.refusals, self.problems);
                    if retained {
                        self.schema.actions.push(Action {
                            name: name.text.clone(),
                            inputs,
                            outputs,
                            refusals,
                            prose: prose(&action.prose),
                        });
                    }
                }
                Signature::Query(query) => {
                    if query.outputs.is_empty() {
                        self.problems.push(QueryNeedsOutputs.at(name.at));
                    }
                    let inputs = self.check_parts(&query.inputs);
                    let outputs = self.check_parts(&query.outputs);
                    if retained && !outputs.is_empty() {
                        self.schema.queries.push(Query {
                            name: name.text.clone(),
                            inputs,
                            shape: query.shape,
                            outputs,
                            prose: prose(&query.prose),
                        });
                    }
                }
            }
        }
    }

    fn check_parts(&mut self, parts: &[written::Part]) -> Vec<Part> {
        let mut names = HashSet::new();
        let mut checked = Vec::new();
        for part in parts {
            match self.check_part(part) {
                Ok(part_type) if names.insert(part_type.name.clone()) => checked.push(part_type),
                Ok(duplicate) => self
                    .problems
                    .push(DuplicatePart(duplicate.name).at(part.at)),
                Err(problem) => self.problems.push(problem),
            }
        }
        checked
    }

    fn check_part(&mut self, part: &written::Part) -> Result<Part, Problem> {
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
        if let Type::Value(name) = &ty
            && !self.schema.value_types.contains(name)
        {
            self.warn_value_type(word.at, name);
            self.schema.value_types.push(name.clone());
        }
        Ok(Part {
            name: part_name(part.name.as_ref(), words),
            count: part.count,
            ty,
        })
    }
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
