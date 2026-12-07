//! Reads and checks `.app` text against concept schemas.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod check;
mod grammar;
mod layout;
mod messages;
mod schema;
mod written;

use std::collections::HashMap;

use concept::schema::Schema;

pub use messages::Kind;
pub use schema::{App, Binding, Instance, OwnedType};
pub use source::{Position, Severity, Text as Name};

/// A diagnostic from reading or checking an application.
pub type Diagnostic = source::Diagnostic<Kind>;

/// The result of reading an application.
#[derive(Clone, Debug)]
pub struct Reading {
    /// The checked application, present only when there are no errors.
    pub app: Option<App>,
    /// Diagnostics in source order.
    pub diagnostics: Vec<Diagnostic>,
}

/// Reads an application given checked concept schemas keyed by concept name.
pub fn read(text: &str, concepts: &HashMap<String, Schema>) -> Reading {
    let mut diagnostics = Vec::new();
    let written = layout::read(text, &mut diagnostics);
    let app = check::check(written, concepts, &mut diagnostics);
    diagnostics.sort_by_key(|diagnostic| diagnostic.at);
    Reading { app, diagnostics }
}
