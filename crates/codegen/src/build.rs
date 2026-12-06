//! Cargo build-script support. No files are written until every concept checks.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use crate::{errors, input, names, render, rules};

/// Reads all `*.concept` files recursively and writes one Rust file per concept.
///
/// Include each `<concept_snake>.rs` within its concept module, alongside the
/// module's hand-written `values` submodule.
pub fn build(concepts_dir: &Path, out_dir: &Path) -> Result<(), String> {
    println!("cargo:rerun-if-changed={}", concepts_dir.display());
    let mut paths = Vec::new();
    concept_paths(concepts_dir, &mut paths)?;
    paths.sort();

    let mut outputs = Vec::new();
    let mut problems = Vec::new();
    let mut claimed: HashMap<PathBuf, &Path> = HashMap::new();
    for path in &paths {
        println!("cargo:rerun-if-changed={}", path.display());
        let result = input::read(path).and_then(|input| {
            for warning in input.warnings {
                println!("cargo:warning={warning}");
            }
            input.concept
        });
        match result {
            Ok(concept) => {
                let module = names::module(&concept.schema.concept);
                let stem = module.strip_prefix("r#").unwrap_or(&module);
                let output = out_dir.join(format!("{stem}.rs"));
                if let Some(first) = claimed.get(&output) {
                    problems.push(errors::collision(&output, first, path));
                } else {
                    claimed.insert(output.clone(), path.as_path());
                    outputs.push((output, concept));
                }
            }
            Err(error) => problems.push(error),
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }

    fs::create_dir_all(out_dir).map_err(|error| errors::io(out_dir, error))?;
    for (output, concept) in outputs {
        // Included items cannot attach inner doc comments to their parent.
        // Keep the text here too; the print command documents the module itself.
        let mut source = String::new();
        rules(&concept.schema, "//", &mut source);
        source.push_str(&render::items(&concept.schema));
        fs::write(&output, concept.with_purpose("//", &source))
            .map_err(|error| errors::io(&output, error))?;
    }
    Ok(())
}

fn concept_paths(dir: &Path, paths: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|error| errors::io(dir, error))? {
        let entry = entry.map_err(|error| errors::io(dir, error))?;
        let path = entry.path();
        if entry
            .file_type()
            .map_err(|error| errors::io(&path, error))?
            .is_dir()
        {
            concept_paths(&path, paths)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "concept")
        {
            paths.push(path);
        }
    }
    Ok(())
}
