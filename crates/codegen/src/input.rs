//! The includable file shared by the build helper and print command.

use std::{
    fmt::Write as _,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
};

use concept::{Reading, Severity, schema::Schema};

use crate::{
    errors,
    render::{self, Interface},
};

/// Reads, checks, and formats a concept's includable Rust file.
pub fn file(path: &Path, warn: impl FnMut(&str)) -> Result<String, String> {
    let (schema, purpose) = read_concept(path, warn)?;
    render_concept(path, &schema, &purpose).map(|(source, _)| source)
}

pub(crate) fn read_concept(
    path: &Path,
    mut warn: impl FnMut(&str),
) -> Result<(Schema, String), String> {
    let source = fs::read_to_string(path).map_err(|error| errors::io(path, error))?;
    let Reading {
        concept,
        schema,
        diagnostics,
    } = concept::read(&source);
    let mut problems = Vec::new();
    for diagnostic in diagnostics {
        let message = errors::diagnostic(path, &diagnostic);
        match diagnostic.severity {
            Severity::Warning => warn(&message),
            Severity::Error => problems.push(message),
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let schema = schema.ok_or_else(|| errors::missing_schema(path))?;
    if !path
        .file_stem()
        .is_some_and(|stem| stem == schema.concept.as_str())
    {
        return Err(errors::concept_name(path, &schema.concept));
    }
    let purpose = concept.map_or_else(String::new, |concept| concept.purpose.text);
    Ok((schema, purpose))
}

pub(crate) fn render_concept(
    path: &Path,
    schema: &Schema,
    purpose: &str,
) -> Result<(String, Interface), String> {
    let mut output = String::new();
    for line in purpose.lines() {
        let _ = writeln!(output, "{}", format!("// {line}").trim_end());
    }
    let (source, interface) = render::render(schema);
    output.push_str(&source);
    Ok((format_rust(path, output)?, interface))
}

pub(crate) fn format_rust(path: &Path, source: String) -> Result<String, String> {
    static RUSTFMT: OnceLock<Option<PathBuf>> = OnceLock::new();
    let Some(rustfmt) = RUSTFMT.get_or_init(find_rustfmt) else {
        return Ok(source);
    };
    let config_dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut child = Command::new(rustfmt)
        .args(["--edition", "2024", "--emit", "stdout"])
        .current_dir(config_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| errors::io(path, error))?;
    let written = child
        .stdin
        .take()
        .map(|mut stdin| stdin.write_all(source.as_bytes()));
    let output = child
        .wait_with_output()
        .map_err(|error| errors::io(path, error))?;
    if !output.status.success() {
        return Err(errors::rustfmt(path, &output.stderr));
    }
    if let Some(Err(error)) = written {
        return Err(errors::io(path, error));
    }
    String::from_utf8(output.stdout)
        .map_err(|error| errors::rustfmt(path, error.to_string().as_bytes()))
}

fn find_rustfmt() -> Option<PathBuf> {
    let rustup = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".cargo")))
        .map(|home| {
            home.join("bin")
                .join(format!("rustup{}", std::env::consts::EXE_SUFFIX))
        })
        .filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("rustup"));
    let output = Command::new(rustup)
        .args([
            "which",
            "--toolchain",
            env!("CARGO_PKG_RUST_VERSION"),
            "rustfmt",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(PathBuf::from(
        std::str::from_utf8(&output.stdout).ok()?.trim(),
    ))
}
