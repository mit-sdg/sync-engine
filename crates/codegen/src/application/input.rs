use std::{
    collections::HashMap,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

use concept::{Severity, schema::Schema};

use crate::{
    build::concept_paths,
    errors,
    input::{format_rust, read_concept, render_concept},
};

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| errors::io(path, error))
}

macro_rules! diagnostics {
    ($path:expr, $items:expr, $warn:expr) => {{
        let mut errors = Vec::new();
        for item in $items {
            let message = format!("{}:{}", $path.display(), item);
            match item.severity {
                Severity::Warning => $warn(&message),
                Severity::Error => errors.push(message),
            }
        }
        if !errors.is_empty() {
            return Err(errors.join("\n"));
        }
    }};
}

fn paths(dir: &Path, extension: &str) -> Result<Vec<PathBuf>, String> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).map_err(|error| errors::io(dir, error))? {
        let entry = entry.map_err(|error| errors::io(dir, error))?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == extension) {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

fn compositions_in(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut compositions = paths(dir, "composition")?;
    let mut dirs = fs::read_dir(dir)
        .map_err(|error| errors::io(dir, error))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| errors::io(dir, error))?;
    dirs.sort_by_key(|entry| entry.file_name());
    for entry in dirs {
        let path = entry.path();
        if entry
            .file_type()
            .map_err(|error| errors::io(&path, error))?
            .is_dir()
            && entry.file_name() != "concepts"
        {
            compositions.extend(compositions_in(&path)?);
        }
    }
    Ok(compositions)
}

struct ConceptFile {
    path: PathBuf,
    name: String,
    purpose: String,
}

struct Checked {
    concepts: Vec<ConceptFile>,
    schemas: HashMap<String, Schema>,
    app: app::App,
    program: composition::checked::Composition,
}

impl Checked {
    fn flow_tree(self) -> String {
        let mut origins = String::from("wire origins\n");
        for instance in &self.app.instances {
            for set in &self.schemas[&instance.concept.text].sets {
                if set.owner == concept::schema::Owner::Concept {
                    let _ = writeln!(
                        origins,
                        "  {}.{} ({})",
                        instance.name.text, set.name, instance.concept.text
                    );
                }
            }
        }
        origins.push('\n');
        let mut tree = self.program.flow_tree;
        let after_header = tree.find("\n\n").map_or(0, |end| end + 2);
        tree.insert_str(after_header, &origins);
        tree
    }
}

fn checked(
    concepts: &Path,
    application: &Path,
    compositions: &Path,
    mut warn: impl FnMut(&str),
) -> Result<Checked, String> {
    let mut files = Vec::new();
    concept_paths(concepts, &mut files)?;
    files.sort();
    let mut schemas = HashMap::new();
    let mut concept_files = Vec::new();
    for path in files {
        let (schema, purpose) = read_concept(&path, &mut warn)?;
        let name = schema.concept.clone();
        if schemas.insert(name.clone(), schema).is_some() {
            return Err(format!("{}: duplicate concept", path.display()));
        }
        concept_files.push(ConceptFile {
            path,
            name,
            purpose,
        });
    }
    let reading = app::read(&read(application)?, &schemas);
    diagnostics!(application, reading.diagnostics, warn);
    let app = reading
        .app
        .ok_or_else(|| format!("{}: no checked app", application.display()))?;
    let files = compositions_in(compositions)?;
    let mut written = Vec::new();
    for path in &files {
        let reading = composition::read(&read(path)?);
        diagnostics!(path, reading.diagnostics, warn);
        written.push(reading.composition);
    }
    let result = composition::check(&written, &app, &schemas);
    let mut errors = Vec::new();
    for item in result.diagnostics {
        let path = files.get(item.file).map_or(compositions, PathBuf::as_path);
        let message = format!("{}:{}", path.display(), item.diagnostic);
        match item.diagnostic.severity {
            Severity::Warning => warn(&message),
            Severity::Error => errors.push(message),
        }
    }
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    let program = result
        .composition
        .ok_or_else(|| format!("{}: no checked compositions", compositions.display()))?;
    Ok(Checked {
        concepts: concept_files,
        schemas,
        app,
        program,
    })
}

/// Reads an app's files and formats the includable application module.
pub fn app_file(
    concepts: &Path,
    application: &Path,
    compositions: &Path,
    warn: impl FnMut(&str),
) -> Result<String, String> {
    let Checked {
        schemas,
        app,
        program,
        ..
    } = checked(concepts, application, compositions, warn)?;
    format_rust(application, super::generate_app(&schemas, &app, &program))
}

/// Builds the concept and application modules used by an application crate.
pub fn build_app(
    concepts: &Path,
    application: &Path,
    compositions: &Path,
    out: &Path,
    warn: impl FnMut(&str),
) -> Result<(), String> {
    for path in [application, compositions] {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    println!("cargo:rerun-if-changed={}", concepts.display());
    let checked = checked(concepts, application, compositions, warn)?;
    let mut interfaces = HashMap::new();
    let mut outputs = Vec::new();
    let mut problems = Vec::new();
    for concept in &checked.concepts {
        println!("cargo:rerun-if-changed={}", concept.path.display());
        let schema = &checked.schemas[&concept.name];
        match render_concept(&concept.path, schema, &concept.purpose) {
            Ok((source, interface)) => {
                interfaces.insert(concept.name.clone(), interface);
                outputs.push((concept.path.as_path(), source));
            }
            Err(error) => problems.push(error),
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let source = super::render_app(
        &checked.schemas,
        &interfaces,
        &checked.app,
        &checked.program,
    );
    let app = (application, format_rust(application, source)?);
    crate::build::write_outputs(out, outputs, Some(app), Vec::new())
}

/// Reads the flow tree of a directory with one app and its composition files.
pub fn flow_tree(dir: &Path, warn: impl FnMut(&str)) -> Result<String, String> {
    let files = paths(dir, "app")?;
    if files.is_empty()
        && let Some(fixtures) = dir
            .ancestors()
            .find(|path| path.file_name().is_some_and(|name| name == "fixtures"))
        && let Some(name) = dir.file_name().and_then(|name| name.to_str())
    {
        let app = fixtures
            .join("apps/examples")
            .join(format!("{}.app", crate::names::title(name)));
        if app.is_file() {
            return checked(&fixtures.join("concepts/examples"), &app, dir, warn)
                .map(Checked::flow_tree);
        }
    }
    let [application] = files.as_slice() else {
        return Err(format!("{}: expected exactly one .app file", dir.display()));
    };
    let concepts = dir.join("concepts");
    let concepts = if concepts.is_dir() {
        concepts.as_path()
    } else {
        dir
    };
    checked(concepts, application, dir, warn).map(Checked::flow_tree)
}
