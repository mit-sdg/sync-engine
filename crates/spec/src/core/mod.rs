//! Reads the layout, line forms, and blocks, then checks the schema.

pub(crate) mod check;
pub(crate) mod grammar;
pub(crate) mod layout;
pub(crate) mod tree;
pub(crate) mod wrap;

use crate::{
    Position,
    problem::Problem,
    written::{Concept, Text, TopLevel},
};
use layout::{Layout, Section, SectionName};

pub(crate) fn concept(
    layout: &Layout,
    problems: &mut Vec<Problem>,
    state: impl FnOnce(&Layout, &mut Vec<Problem>) -> Vec<TopLevel>,
) -> Option<Concept> {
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
    let state = state(layout, problems);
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
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a == b {
        return false;
    }
    let (short, long) = if a.len() <= b.len() {
        (&a, &b)
    } else {
        (&b, &a)
    };
    if long.len() - short.len() > 1 {
        return false;
    }
    let same = short
        .iter()
        .zip(long.iter())
        .take_while(|(x, y)| x == y)
        .count();
    if short.len() < long.len() {
        return short[same..] == long[same + 1..];
    }
    let changed = short[same + 1..] == long[same + 1..];
    let swapped = same + 1 < short.len()
        && short[same] == long[same + 1]
        && short[same + 1] == long[same]
        && short[same + 2..] == long[same + 2..];
    changed || swapped
}
