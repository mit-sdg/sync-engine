//! Helpers shared by the tests.

#![allow(dead_code)]

use spec::written::TopLevel;
use spec::{Kind, Reading};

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

/// Reads a concept with the given state lines and returns its state and the
/// kinds of every diagnostic.
pub fn read_state(state: &[&str]) -> (Vec<TopLevel>, Vec<Kind>) {
    let reading = spec::read(&with_state(state));
    let state = reading
        .concept
        .as_ref()
        .map(|concept| concept.state.clone())
        .unwrap_or_default();
    (state, kinds(&reading))
}

pub fn kinds(reading: &Reading) -> Vec<Kind> {
    reading
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.kind)
        .collect()
}

/// The path of a file under the workspace's `concepts/` folder.
pub fn concepts_path(relative: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../concepts")
        .join(relative)
}
