//! Every example concept in `concepts/examples` reads and checks without diagnostics.

mod common;

use common::concepts_path;

#[test]
fn every_example_concept_reads_cleanly() {
    let mut files: Vec<_> = std::fs::read_dir(concepts_path("examples"))
        .expect("the examples folder")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "concept")
        })
        .collect();
    files.sort();
    assert_eq!(files.len(), 11);
    for path in files {
        let source = std::fs::read_to_string(&path).expect("a readable file");
        let reading = spec::read(&source);
        let messages: Vec<String> = reading
            .diagnostics
            .iter()
            .map(ToString::to_string)
            .collect();
        assert!(
            messages.is_empty(),
            "{}:\n{}",
            path.display(),
            messages.join("\n")
        );
        let concept = reading.concept.expect("a concept");
        let schema = reading.schema.expect("a schema");
        assert_eq!(schema.concept, concept.name.text);
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        assert_eq!(concept.name.text, stem, "the file name matches the concept");
    }
}
