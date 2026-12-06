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

/// A position in a `.concept` file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// The result of reading a `.concept` file.
#[derive(Clone, Debug)]
pub struct Reading {
    pub concept: Option<Concept>,
    /// The recovered schema.
    pub schema: Option<Schema>,
    /// Diagnostics in source order.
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
