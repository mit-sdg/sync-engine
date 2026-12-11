//! Helpers shared by the tests.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use concept::Reading;
use concept::schema::{Schema, Type};
use concept::written::{Declaration, Field, FieldKind, Member, Name, TopLevel};

/// The line number of the first state line in a file made by [`with_state`].
pub const FIRST_STATE_LINE: usize = 10;

/// A complete concept whose state section is `state`, one line per entry.
/// Each entry is indented by one level under `state`.
pub fn with_state(state: &[&str]) -> String {
    let state: Vec<String> = state.iter().map(|line| format!("  {line}")).collect();
    format!(
        "concept Example [Item]\n\npurpose\n  Exists for tests.\n\nprinciple\n  Nothing happens.\n\nstate\n{}\n\nactions\n  act ()\n",
        state.join("\n")
    )
}

pub fn check(lines: &[&str]) -> (Schema, Vec<String>) {
    let reading = concept::read(&with_state(lines));
    let diagnostics = located(&reading);
    (reading.schema.unwrap(), diagnostics)
}

pub fn field_types(fields: &[concept::schema::Field]) -> Vec<(&str, concept::schema::Type)> {
    fields
        .iter()
        .map(|field| (field.name.as_str(), field.ty.clone()))
        .collect()
}

pub fn subset_member(set: &str, qualifier: &str) -> Type {
    Type::SubsetMember {
        set: set.into(),
        qualifier: qualifier.into(),
    }
}

pub fn stage(classification: &str) -> Type {
    Type::Classification(classification.into())
}

/// Returns the written state and the locations and kinds of its diagnostics.
pub fn read_state(state: &[&str]) -> (Vec<TopLevel>, Vec<String>) {
    let reading = concept::read(&with_state(state));
    let state = reading
        .concept
        .as_ref()
        .map(|concept| concept.state.clone())
        .unwrap_or_default();
    (state, located(&reading))
}

pub fn located(reading: &Reading) -> Vec<String> {
    reading
        .diagnostics
        .iter()
        .map(|diagnostic| {
            format!(
                "{}:{} {:?}",
                diagnostic.at.line, diagnostic.at.column, diagnostic.kind
            )
        })
        .collect()
}

/// The path of a file under the workspace's `fixtures/concepts/` folder.
pub fn concepts_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/concepts")
        .join(relative)
}

/// Finds the concept fixtures in path order.
pub fn concept_files(dir: &str) -> Vec<PathBuf> {
    let directory = concepts_path(dir);
    let entries = std::fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", directory.display()));
    let mut files = Vec::new();
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| {
                panic!("cannot read an entry in {}: {error}", directory.display())
            })
            .path();
        if path
            .extension()
            .is_some_and(|extension| extension == "concept")
        {
            files.push(path);
        }
    }
    files.sort();
    files
}

pub fn texts(names: &[Name]) -> Vec<&str> {
    names.iter().map(|name| name.text.as_str()).collect()
}

pub fn declarations(state: &[TopLevel]) -> Vec<&Declaration> {
    state
        .iter()
        .filter_map(|top| match top {
            TopLevel::Declaration(declaration) => Some(declaration),
            _ => None,
        })
        .collect()
}

pub fn fields(declaration: &Declaration) -> Vec<&Field> {
    declaration
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) => Some(field),
            _ => None,
        })
        .collect()
}

pub fn classification(declaration: &Declaration) -> (&Field, &[Name]) {
    fields(declaration)
        .into_iter()
        .find_map(|field| match &field.kind {
            FieldKind::Classification { values, .. } => Some((field, values.as_slice())),
            _ => None,
        })
        .expect("a classification")
}

/// Rewrites the indentation of a two-space fixture.
pub fn reindent(source: &str, unit: &str) -> String {
    source
        .lines()
        .map(|line| {
            let content = line.trim_start_matches(' ');
            let depth = (line.len() - content.len()) / 2;
            format!("{}{content}", unit.repeat(depth))
        })
        .collect::<Vec<_>>()
        .join("\n")
}
