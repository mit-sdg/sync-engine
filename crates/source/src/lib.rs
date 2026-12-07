//! Positions, layout, comments, and diagnostics shared by language readers.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod diagnostic;
mod layout;

pub use diagnostic::{Diagnostic, Severity};
pub use layout::{
    Indent, IndentUnit, Indentation, IndentationProblem, Line, Strings, lines, without_comment,
};

/// A 1-based line and character column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// A positioned piece of text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub text: String,
    pub at: Position,
}
