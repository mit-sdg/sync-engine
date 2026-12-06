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
mod lines;
pub mod schema;
mod sections;
mod state;
mod written;

pub use errors::{Diagnostic, Kind, Position, Severity};
pub use schema::{
    ClassificationType, ContainmentRule, Declared, Field as SchemaField, Owner, Schema, Set,
    Singleton, SingletonCount, Subset, SubsetKind, Type, Unique,
};
pub use written::{
    Classification, Collection, Concept, Containment, Count, Declaration, Field, FieldKind, Member,
    Name, RuleLine, Text, TopLevel, UniqueLine,
};

use sections::{Layout, Section, SectionName};
use unicode_normalization::UnicodeNormalization;

/// What reading a `.concept` file produced.
#[derive(Clone, Debug)]
pub struct Reading {
    /// The concept as written, if its header could be read.
    pub concept: Option<Concept>,
    /// The state resolved as far as possible, if there is a concept.
    pub schema: Option<Schema>,
    /// Every error and warning, in source order.
    pub diagnostics: Vec<Diagnostic>,
}

/// Reads the text of a `.concept` file.
pub fn read(source: &str) -> Reading {
    let source: String = source.nfc().collect();
    let mut diagnostics = Vec::new();
    let lines = lines::read_lines(&source, &mut diagnostics);
    let layout = sections::split(lines, &mut diagnostics);
    let concept = concept(&layout, &mut diagnostics);
    let schema = concept
        .as_ref()
        .map(|concept| check::check(concept, &mut diagnostics));
    diagnostics.sort_by_key(|diagnostic| diagnostic.at);
    Reading {
        concept,
        schema,
        diagnostics,
    }
}

fn concept(layout: &Layout, diagnostics: &mut Vec<Diagnostic>) -> Option<Concept> {
    let header = layout.header.as_ref()?;
    let (name, parameters) = grammar::header(header, diagnostics)?;
    let start = header.position(0);
    let section = |wanted: SectionName| {
        layout
            .sections
            .iter()
            .find(|section| section.name == wanted)
    };
    let text = |found: Option<&Section>, join: fn(&[lines::Line]) -> String| match found {
        Some(section) => Text {
            text: join(&section.lines),
            at: section.at,
        },
        None => Text {
            text: String::new(),
            at: start,
        },
    };
    let state = match section(SectionName::State) {
        Some(section) => state::state(&lines::tree(&section.lines), diagnostics),
        None => Vec::new(),
    };
    Some(Concept {
        name,
        parameters,
        purpose: text(section(SectionName::Purpose), sections::prose),
        principle: text(section(SectionName::Principle), sections::prose),
        state,
        actions: text(section(SectionName::Actions), sections::raw),
        queries: section(SectionName::Queries).map(|found| text(Some(found), sections::raw)),
    })
}
