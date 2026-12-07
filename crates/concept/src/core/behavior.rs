//! Reads signatures and their indented behavior lines.

use super::{
    check,
    grammar::{self, Behavior},
    layout::{Layout, SectionName},
};
use crate::{problem::Problem, written::Signature};

pub(super) fn read(
    layout: &Layout,
    name: SectionName,
    problems: &mut Vec<Problem>,
) -> Vec<Signature> {
    let mut signatures = Vec::new();
    for section in layout.sections(name) {
        let mut lines = section
            .lines
            .iter()
            .filter(|line| !line.is_blank() || line.depth > 1)
            .peekable();
        while let Some(line) = lines.next() {
            if line.is_blank() {
                continue;
            }
            line.check_depth(1, problems);
            let signature = grammar::signature(line, problems);
            let mut refusals = Vec::new();
            let mut prose = Vec::new();
            while let Some(line) = lines.next_if(|line| {
                let text = line.parsed_text();
                if line.depth > 1 {
                    !grammar::is_signature(text)
                } else {
                    grammar::starts_directive(text) && !grammar::starts_signature(text)
                }
            }) {
                line.check_depth(2, problems);
                match grammar::behavior(line, problems) {
                    Some(Behavior::Refusal(refusal)) => refusals.push(refusal),
                    Some(Behavior::Prose(text)) => prose.push(text),
                    None => {}
                }
            }
            if let Some(signature) = signature {
                signatures.push(Signature {
                    refusals,
                    prose,
                    ..signature
                });
            } else if name == SectionName::Queries {
                check::reject_query_refusals(&refusals, problems);
            } else {
                check::check_refusals(&refusals, problems);
            }
        }
    }
    signatures
}
