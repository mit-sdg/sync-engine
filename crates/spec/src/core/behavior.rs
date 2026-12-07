//! Reads signatures and their indented behavior lines.

use super::{
    check,
    grammar::{self, Behavior, Signature},
    layout::{Layout, Section, SectionName},
};
use crate::{
    problem::{Problem, ProblemKind::*},
    written::{Action, Query, QueryShape, Refusal, Text},
};

pub(super) fn actions(layout: &Layout, problems: &mut Vec<Problem>) -> Vec<Action> {
    let mut actions = Vec::new();
    for section in layout.sections(SectionName::Actions) {
        for entry in read(section, SectionName::Actions, problems) {
            let Signature {
                name,
                inputs,
                outputs,
            } = entry.signature;
            let outputs = outputs.map_or_else(Vec::new, |outputs| {
                if outputs.shape != QueryShape::One {
                    problems.push(ActionOutputShape.at(outputs.at));
                } else if outputs.parts.is_empty() {
                    problems.push(EmptyActionOutputs.at(outputs.at));
                }
                outputs.parts
            });
            actions.push(Action {
                name,
                inputs,
                outputs,
                refusals: entry.refusals,
                prose: entry.prose,
            });
        }
    }
    actions
}

pub(super) fn queries(layout: &Layout, problems: &mut Vec<Problem>) -> Option<Vec<Query>> {
    layout.section(SectionName::Queries)?;
    let mut queries = Vec::new();
    for section in layout.sections(SectionName::Queries) {
        for entry in read(section, SectionName::Queries, problems) {
            let Signature {
                name,
                inputs,
                outputs,
            } = entry.signature;
            let (shape, outputs) = outputs.map_or((QueryShape::One, Vec::new()), |outputs| {
                (outputs.shape, outputs.parts)
            });
            queries.push(Query {
                name,
                inputs,
                shape,
                outputs,
                prose: entry.prose,
            });
        }
    }
    Some(queries)
}

struct Entry {
    signature: Signature,
    refusals: Vec<Refusal>,
    prose: Vec<Text>,
}

fn read(section: &Section, name: SectionName, problems: &mut Vec<Problem>) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut lines = section
        .lines
        .iter()
        .filter(|line| !line.is_blank())
        .peekable();
    while let Some(line) = lines.next() {
        line.check_depth(1, problems);
        let signature = grammar::signature(line, problems);
        let mut refusals = Vec::new();
        let mut prose = Vec::new();
        while let Some(line) = lines.next_if(|line| {
            let text = line.parsed_text();
            line.depth > 1 || (grammar::starts_directive(text) && !grammar::starts_signature(text))
        }) {
            line.check_depth(2, problems);
            match grammar::behavior(line, problems) {
                Some(Behavior::Refusal(_)) if name == SectionName::Queries => {
                    problems.push(RefusalInQuery.at(line.position(0)));
                }
                Some(Behavior::Refusal(refusal)) => refusals.push(refusal),
                Some(Behavior::Prose(text)) => prose.push(text),
                None => {}
            }
        }
        if let Some(signature) = signature {
            entries.push(Entry {
                signature,
                refusals,
                prose,
            });
        } else {
            check::check_refusals(&refusals, problems);
        }
    }
    entries
}
