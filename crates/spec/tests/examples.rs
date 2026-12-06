//! Every example concept in `concepts/examples` reads and checks without diagnostics.

mod common;

use common::{concept_files, located};

#[test]
fn every_example_concept_reads_cleanly() {
    let files = concept_files("examples");
    assert_eq!(files.len(), 11);
    for path in files {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        let reading = spec::read(&source);
        assert_eq!(
            located(&reading),
            Vec::<String>::new(),
            "{}",
            path.display()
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
