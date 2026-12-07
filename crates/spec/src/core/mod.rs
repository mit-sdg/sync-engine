//! Concept reading and checking.

mod behavior;
mod check;
pub(crate) mod grammar;
pub(crate) mod layout;
pub(crate) mod tree;
pub(crate) mod wrap;

use crate::{
    Position,
    problem::Problem,
    schema::Schema,
    written::{Concept, Name, Text},
};
use layout::{Layout, Section, SectionName};

pub(crate) fn concept(layout: &Layout, problems: &mut Vec<Problem>) -> Option<(Concept, Schema)> {
    let header = layout
        .header
        .as_ref()
        .and_then(|line| grammar::header(line, problems));
    let has_header = header.is_some();
    let (name, parameters) = header.unwrap_or_else(|| {
        let at = Position { line: 1, column: 1 };
        (
            Name {
                text: String::new(),
                at,
            },
            Vec::new(),
        )
    });
    let empty = Text {
        text: String::new(),
        at: Position {
            line: name.at.line,
            column: 1,
        },
    };
    let concept = Concept {
        name,
        parameters,
        purpose: layout
            .section(SectionName::Purpose)
            .map_or_else(|| empty.clone(), Section::prose),
        principle: layout
            .section(SectionName::Principle)
            .map_or_else(|| empty.clone(), Section::prose),
        state: tree::read(layout, problems),
        actions: behavior::read(layout, SectionName::Actions, problems),
        queries: layout
            .section(SectionName::Queries)
            .map(|_| behavior::read(layout, SectionName::Queries, problems)),
    };
    let schema = check::check(&concept, problems);
    has_header.then_some((concept, schema))
}

/// Tests for one spelling edit, including a swap.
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
