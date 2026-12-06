//! The exact wording of messages for files with mistakes, kept in
//! `concepts/bad/*.expected` so wording changes show up in review.
//!
//! To refresh the expected files after a deliberate wording change, run the
//! tests with `UPDATE_EXPECTED=1`.

mod common;

use common::concepts_path;

#[test]
fn messages_for_bad_concepts_match_the_expected_files() {
    let mut files: Vec<_> = std::fs::read_dir(concepts_path("bad"))
        .expect("the bad folder")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "concept")
        })
        .collect();
    files.sort();
    assert!(!files.is_empty());
    let update = std::env::var_os("UPDATE_EXPECTED").is_some();
    for path in files {
        let source = std::fs::read_to_string(&path).expect("a readable file");
        let messages: Vec<String> = spec::read(&source)
            .diagnostics
            .iter()
            .map(ToString::to_string)
            .collect();
        let actual = messages.join("\n") + "\n";
        let expected_path = path.with_extension("expected");
        if update {
            std::fs::write(&expected_path, &actual).expect("a writable expected file");
            continue;
        }
        let expected = std::fs::read_to_string(&expected_path).unwrap_or_default();
        assert_eq!(actual, expected, "messages for {}", path.display());
    }
}
