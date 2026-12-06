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
mod format;
mod input;
mod model;
mod names;
mod render;
mod state;

use std::fmt::Write;

use spec::schema::Schema;

pub use build::build;

/// Generates a Rust module from a checked schema.
/// Handwritten value types must be plain data that cannot change through shared references.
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
