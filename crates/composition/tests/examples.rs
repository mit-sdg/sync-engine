use std::{fs, path::Path};

fn examples(directory: &str, count: usize) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/compositions");
    let mut files: Vec<_> = fs::read_dir(root.join(directory))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "composition"))
        .collect();
    files.sort();
    assert_eq!(files.len(), count);
    let mut diagnostics = Vec::new();
    for file in files {
        let result = composition::read(&fs::read_to_string(&file).unwrap());
        assert!(
            !result.composition.declarations.is_empty(),
            "{file:?}: {:?}",
            result.diagnostics
        );
        diagnostics.extend(
            result
                .diagnostics
                .into_iter()
                .map(|d| format!("{}:{d}", file.display())),
        );
    }
    assert!(diagnostics.is_empty(), "\n{}", diagnostics.join("\n"));
}

#[test]
fn commons_after_examples_read_cleanly() {
    examples("commons", 34);
}

#[test]
fn language_examples_read_cleanly() {
    examples("examples", 6);
}
