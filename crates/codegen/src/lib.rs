//! Generates Rust interfaces for checked SSF concepts.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod access;
mod build;
mod classifications;
mod collections;
mod errors;
mod facts;
mod identity_lookups;
mod input;
mod model;
mod names;
mod render;
mod signatures;
mod state;

use std::fmt::Write;

use concept::schema::Schema;

pub use build::build;
pub use input::file;

/// Generates includable Rust from a checked schema.
/// Handwritten value types must be plain data that cannot change through shared references.
pub fn generate(schema: &Schema) -> String {
    let mut source = String::new();
    for rule in &schema.rules {
        let _ = writeln!(source, "// Rule: {rule}");
    }
    source.push_str(&render::items(schema));
    source
}
