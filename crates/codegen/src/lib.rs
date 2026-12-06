//! Generates the typed Rust state interface to checked SSF concepts.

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
mod input;
mod model;
mod names;
mod render;
mod state;

use std::fmt::Write;

use spec::schema::Schema;

pub use build::build;

/// Generates one Rust module from a checked schema.
///
/// Use the file-based entry points to include the concept's purpose, which is
/// part of the written concept, not the checked schema.
pub fn generate(schema: &Schema) -> String {
    let mut source = String::new();
    rules(schema, "///", &mut source);
    let _ = writeln!(source, "pub mod {} {{", names::module(&schema.concept));
    for line in render::items(schema).lines() {
        if line.is_empty() {
            source.push('\n');
        } else {
            let _ = writeln!(source, "    {line}");
        }
    }
    source.push_str("}\n");
    source
}

fn rules(schema: &Schema, marker: &str, source: &mut String) {
    for rule in &schema.rules {
        let _ = writeln!(source, "{marker} Rule: {rule}");
    }
}
