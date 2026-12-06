//! Reads the layout, line forms, and blocks, then checks the schema.

pub(crate) mod check;
pub(crate) mod grammar;
pub(crate) mod layout;
pub(crate) mod tree;
pub(crate) mod wrap;

use crate::{
    Position,
    problem::Problem,
    written::{Concept, Text},
};
use layout::{Layout, Section, SectionName};

pub(crate) fn concept(layout: &Layout, problems: &mut Vec<Problem>) -> Option<Concept> {
    let header = layout
        .header
        .as_ref()
        .and_then(|line| match grammar::header(line) {
            Ok(header) => Some(header),
            Err(error) => {
                problems.push(error);
                None
            }
        });
    let state = tree::read(layout, problems);
    let (name, parameters) = header?;
    let empty = Text {
        text: String::new(),
        at: Position {
            line: name.at.line,
            column: 1,
        },
    };
    Some(Concept {
        name,
        parameters,
        purpose: layout
            .section(SectionName::Purpose)
            .map_or_else(|| empty.clone(), Section::prose),
        principle: layout
            .section(SectionName::Principle)
            .map_or_else(|| empty.clone(), Section::prose),
        state,
        actions: layout
            .section(SectionName::Actions)
            .map_or(empty, Section::raw),
        queries: layout.section(SectionName::Queries).map(Section::raw),
    })
}

/// Whether two words differ by one letter changed, added, or removed, or by
/// two neighbouring letters swapped.
pub(crate) fn one_edit_apart(a: &str, b: &str) -> bool {
    let (mut left, mut right) = (a.chars(), b.chars());
    loop {
        match (left.next(), right.next()) {
            (None, None) => return false,
            (Some(a), Some(b)) if a == b => {}
            (Some(a), Some(b)) => {
                return left.clone().eq(right.clone())
                    || left.clone().eq(std::iter::once(b).chain(right.clone()))
                    || right.clone().eq(std::iter::once(a).chain(left.clone()))
                    || (left.next() == Some(b) && right.next() == Some(a) && left.eq(right));
            }
            (Some(_), None) => return left.next().is_none(),
            (None, Some(_)) => return right.next().is_none(),
        }
    }
}
