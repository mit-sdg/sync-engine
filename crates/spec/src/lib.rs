//! Reads `.concept` files: the layout, the header, the sections, and the
//! state lines.
//!
//! [`read`] is the only entry point. It takes text and returns what was
//! written and its checked schema, with every problem found. It does no input or output.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod check;
mod errors;
mod grammar;
mod hints;
mod layout;
pub mod schema;
mod state;
pub mod written;

pub use errors::{Diagnostic, Kind, Position, Severity};

use std::collections::HashSet;

use layout::{Layout, Section, SectionName};
use schema::Schema;
use written::{Concept, Text};

/// What reading a `.concept` file produced.
#[derive(Clone, Debug)]
pub struct Reading {
    /// The concept as written, if its header could be read.
    pub concept: Option<Concept>,
    /// The state resolved as far as possible, if there is a concept.
    /// The schema is consistent only when there are no errors.
    pub schema: Option<Schema>,
    /// Diagnostics in source order, with at most one error per line.
    pub diagnostics: Vec<Diagnostic>,
}

/// Reads the text of a `.concept` file.
pub fn read(source: &str) -> Reading {
    let mut diagnostics = Vec::new();
    let layout = layout::read(source, &mut diagnostics);
    let mut unrecognized = Vec::new();
    let concept = concept(&layout, &mut unrecognized, &mut diagnostics);
    let schema = concept
        .as_ref()
        .map(|concept| check::check(concept, &unrecognized, &mut diagnostics));
    // Retain the first error in pipeline order before sorting by location.
    let mut errors = HashSet::new();
    diagnostics.retain(|diagnostic| {
        diagnostic.severity != Severity::Error || errors.insert(diagnostic.at.line)
    });
    diagnostics.retain(|diagnostic| {
        diagnostic.severity == Severity::Error || !errors.contains(&diagnostic.at.line)
    });
    diagnostics.sort_by_key(|diagnostic| diagnostic.at);
    Reading {
        concept,
        schema,
        diagnostics,
    }
}

fn concept(
    layout: &Layout,
    unrecognized: &mut Vec<String>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Concept> {
    let header = layout
        .header
        .as_ref()
        .and_then(|line| match grammar::header(line) {
            Ok(header) => Some(header),
            Err(error) => {
                diagnostics.push(error);
                None
            }
        });
    let state = state::read(
        layout.sections(SectionName::State),
        unrecognized,
        diagnostics,
    );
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
