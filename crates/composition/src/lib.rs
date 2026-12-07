//! Reads and checks `.composition` declarations.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod check;
mod flow;
mod grammar;
mod layout;
mod messages;
mod reader;

pub mod checked;
pub mod written;

pub use check::{Checking, check};

pub use messages::Kind;
pub use source::{Position, Severity};

pub type Diagnostic = source::Diagnostic<Kind>;

/// A diagnostic and the index of its file in the checked input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckDiagnostic {
    pub file: usize,
    pub diagnostic: Diagnostic,
}

/// The declarations and syntax diagnostics from one file.
#[derive(Debug, Default)]
pub struct Reading {
    pub composition: written::Composition,
    pub diagnostics: Vec<Diagnostic>,
}

/// Reads a composition without resolving names or checking types.
pub fn read(text: &str) -> Reading {
    let mut diagnostics = Vec::new();
    let lines = layout::read(text, &mut diagnostics);
    let composition = reader::read(&lines, &mut diagnostics);
    diagnostics.sort_by_key(|diagnostic| (diagnostic.at.line, diagnostic.at.column));
    Reading {
        composition,
        diagnostics,
    }
}
