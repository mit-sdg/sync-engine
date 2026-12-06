//! The file boundary shared by the build helper and the print command.

use std::{fmt::Write, fs, path::Path};

use spec::{Reading, Severity, schema::Schema};

use crate::errors;

pub(crate) struct Input {
    pub warnings: Vec<String>,
    pub concept: Result<Concept, String>,
}

pub(crate) struct Concept {
    pub schema: Schema,
    purpose: String,
}

impl Concept {
    pub(crate) fn with_purpose(&self, marker: &str, generated: &str) -> String {
        let mut source = String::new();
        for line in self.purpose.lines() {
            if line.is_empty() {
                let _ = writeln!(source, "{marker}");
            } else {
                let _ = writeln!(source, "{marker} {line}");
            }
        }
        if !self.purpose.is_empty() && !self.schema.rules.is_empty() {
            let _ = writeln!(source, "{marker}");
        }
        source.push_str(generated);
        source
    }
}

pub(crate) fn read(path: &Path) -> Result<Input, String> {
    let source = fs::read_to_string(path).map_err(|error| errors::io(path, error))?;
    let Reading {
        concept,
        schema,
        diagnostics,
    } = spec::read(&source);
    let mut warnings = Vec::new();
    let mut problems = Vec::new();
    for diagnostic in diagnostics {
        let message = errors::diagnostic(path, &diagnostic);
        match diagnostic.severity {
            Severity::Warning => warnings.push(message),
            Severity::Error => problems.push(message),
        }
    }
    let concept = if problems.is_empty() {
        schema
            .ok_or_else(|| errors::missing_schema(path))
            .and_then(|schema| {
                if path
                    .file_stem()
                    .is_some_and(|stem| stem == schema.concept.as_str())
                {
                    Ok(Concept {
                        schema,
                        purpose: concept.map_or_else(String::new, |concept| concept.purpose.text),
                    })
                } else {
                    Err(errors::concept_name(path, &schema.concept))
                }
            })
    } else {
        Err(problems.join("\n"))
    };
    Ok(Input { warnings, concept })
}
