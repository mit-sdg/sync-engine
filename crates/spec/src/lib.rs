//! Reads `.concept` text into what was written, a checked schema, and diagnostics.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod core;
mod problem;
mod recover;
mod report;
pub mod schema;
pub mod written;

pub use report::{Diagnostic, Kind, Severity};

use schema::Schema;
use written::Concept;

/// Where something is in a `.concept` file. Lines and columns start at 1, and
/// columns count characters, not bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// What reading a `.concept` file produced.
#[derive(Clone, Debug)]
pub struct Reading {
    /// The concept as written, if its header could be read.
    pub concept: Option<Concept>,
    /// The state resolved as far as possible, if there is a concept.
    /// The schema is consistent only when there are no errors.
    pub schema: Option<Schema>,
    /// Diagnostics in source order. A line gets at most one error, plus any missing sections.
    pub diagnostics: Vec<Diagnostic>,
}

/// Reads the text of a `.concept` file.
pub fn read(source: &str) -> Reading {
    let mut problems = Vec::new();
    let layout = core::layout::read(source, &mut problems);
    let concept = core::concept(&layout, &mut problems);
    let schema = concept
        .as_ref()
        .map(|concept| core::check::check(concept, &mut problems));
    Reading {
        concept,
        schema,
        diagnostics: report::diagnostics(problems),
    }
}
