use std::{
    collections::{BTreeSet, HashMap},
    fs, io,
    path::{Component, Path, PathBuf},
};

use crate::{GENERATED_HEADER, errors, file, names};

/// Generates includable Rust files from a tree of `.concept` files.
pub fn build(concepts_dir: &Path, out_dir: &Path) -> Result<(), String> {
    println!("cargo:rerun-if-changed={}", concepts_dir.display());
    let mut paths = Vec::new();
    concept_paths(concepts_dir, &mut paths)?;
    paths.sort();

    let mut outputs = Vec::new();
    let mut problems = Vec::new();
    for path in &paths {
        println!("cargo:rerun-if-changed={}", path.display());
        match file(path, |warning| println!("cargo:warning={warning}")) {
            Ok(source) => outputs.push((path.as_path(), source)),
            Err(error) => problems.push(error),
        }
    }
    write_outputs(out_dir, outputs, None, problems)
}

pub(crate) fn write_outputs(
    out_dir: &Path,
    modules: Vec<(&Path, String)>,
    app: Option<(&Path, String)>,
    mut problems: Vec<String>,
) -> Result<(), String> {
    let mut outputs = Vec::new();
    let mut claimed: HashMap<PathBuf, &Path> = HashMap::new();
    if let Some((path, source)) = app {
        let output = out_dir.join("app.rs");
        claimed.insert(output.clone(), path);
        outputs.push((output, source));
    }
    for (path, source) in modules {
        let concept = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        let module = names::module(concept);
        let output = out_dir.join(format!("{}.rs", crate::model::bare(&module)));
        if let Some(first) = claimed.get(&output) {
            problems.push(errors::collision(&output, first, path));
        } else {
            claimed.insert(output.clone(), path);
            outputs.push((output, source));
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }

    fs::create_dir_all(out_dir).map_err(|error| errors::io(out_dir, error))?;
    let manifest = out_dir.join(".codegen-outputs");
    let previous = match fs::read_to_string(&manifest) {
        Ok(previous) => previous,
        Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(errors::io(&manifest, error)),
    };
    let mut written = BTreeSet::new();
    for (output, source) in outputs {
        fs::write(&output, source).map_err(|error| errors::io(&output, error))?;
        if let Some(name) = output.file_name().and_then(|name| name.to_str()) {
            written.insert(name.to_owned());
        }
    }
    for name in previous.lines() {
        let path = Path::new(name);
        let mut parts = path.components();
        if !written.contains(name)
            && matches!(parts.next(), Some(Component::Normal(part)) if part == name)
            && parts.next().is_none()
            && path.extension().is_some_and(|extension| extension == "rs")
        {
            let stale = out_dir.join(path);
            match fs::remove_file(&stale) {
                Ok(()) => (),
                Err(error) if error.kind() == io::ErrorKind::NotFound => (),
                Err(error) => return Err(errors::io(&stale, error)),
            }
        }
    }
    let names = written.into_iter().collect::<Vec<_>>().join("\n");
    fs::write(&manifest, format!("{GENERATED_HEADER}{names}"))
        .map_err(|error| errors::io(&manifest, error))
}

pub(crate) fn concept_paths(dir: &Path, paths: &mut Vec<PathBuf>) -> Result<(), String> {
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
