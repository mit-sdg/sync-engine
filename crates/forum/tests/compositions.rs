use std::{
    collections::HashMap,
    env, fs,
    path::{Path, PathBuf},
};

use composition::{Diagnostic, Kind, Severity};

fn files(directory: &Path, extension: &str) -> Vec<PathBuf> {
    let mut paths: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|value| value == extension))
        .collect();
    paths.sort();
    paths
}

#[test]
fn forum_compositions_check_and_match_the_flow_tree() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("app");
    let concepts: HashMap<_, _> = files(&directory.join("concepts"), "concept")
        .into_iter()
        .map(|path| {
            let reading = concept::read(&fs::read_to_string(&path).unwrap());
            assert!(
                reading.diagnostics.is_empty(),
                "{}: {:#?}",
                path.display(),
                reading.diagnostics
            );
            let schema = reading.schema.unwrap();
            (schema.concept.clone(), schema)
        })
        .collect();
    let reading = app::read(
        &fs::read_to_string(directory.join("Forum.app")).unwrap(),
        &concepts,
    );
    assert!(reading.diagnostics.is_empty(), "{:#?}", reading.diagnostics);
    let app = reading.app.unwrap();

    let paths = files(&directory.join("compositions"), "composition");
    let mut diagnostics = Vec::new();
    let compositions: Vec<_> = paths
        .iter()
        .map(|path| {
            let reading = composition::read(&fs::read_to_string(path).unwrap());
            diagnostics.extend(
                reading
                    .diagnostics
                    .into_iter()
                    .map(|diagnostic| (path, diagnostic)),
            );
            reading.composition
        })
        .collect();
    assert_no_diagnostics(&diagnostics);

    let checked = composition::check(&compositions, &app, &concepts);
    // The flow tree snapshots every unchecked client identity.
    diagnostics.extend(
        checked
            .diagnostics
            .into_iter()
            .filter(|entry| {
                entry.diagnostic.kind != Kind::UncheckedClientIdentity
                    || entry.diagnostic.severity != Severity::Warning
            })
            .map(|entry| (&paths[entry.file], entry.diagnostic)),
    );
    assert_no_diagnostics(&diagnostics);
    let flow_tree = checked.composition.unwrap().flow_tree;

    let snapshot = directory.join("Forum.flow");
    if env::var_os("UPDATE_EXPECTED").is_some_and(|value| value == "1") {
        fs::write(&snapshot, &flow_tree).unwrap();
    }
    assert_eq!(flow_tree, fs::read_to_string(snapshot).unwrap());
}

fn assert_no_diagnostics(diagnostics: &[(&PathBuf, Diagnostic)]) {
    let messages: Vec<_> = diagnostics
        .iter()
        .map(|(path, diagnostic)| {
            format!(
                "{}:{}:{}: {:?}: {}",
                path.file_name().unwrap().to_string_lossy(),
                diagnostic.at.line,
                diagnostic.at.column,
                diagnostic.kind,
                diagnostic.message
            )
        })
        .collect();
    assert!(messages.is_empty(), "\n{}", messages.join("\n"));
}
