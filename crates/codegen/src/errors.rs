//! Messages for the file-based entry points.

use std::{io, path::Path};

use concept::Diagnostic;

pub(crate) fn diagnostic(path: &Path, diagnostic: &Diagnostic) -> String {
    format!(
        "{}:{}:{}: {}",
        path.display(),
        diagnostic.at.line,
        diagnostic.at.column,
        diagnostic.message
    )
}

pub(crate) fn io(path: &Path, error: io::Error) -> String {
    format!("{}: {error}", path.display())
}

pub(crate) fn concept_name(path: &Path, name: &str) -> String {
    format!(
        "{}: The file stem must match the concept name {name:?}.",
        path.display()
    )
}

pub(crate) fn missing_schema(path: &Path) -> String {
    format!("{}: The reader returned no schema.", path.display())
}

pub(crate) fn rustfmt(path: &Path, stderr: &[u8]) -> String {
    format!(
        "{}: rustfmt: {}",
        path.display(),
        String::from_utf8_lossy(stderr).trim()
    )
}

pub(crate) fn collision(output: &Path, first: &Path, second: &Path) -> String {
    format!(
        "{} and {} both generate {}.",
        first.display(),
        second.display(),
        output.display()
    )
}
