//! Snapshots of the rustfmt-formatted print output, next to each example concept.

use std::{fs, path::Path, process::Command};

#[test]
fn the_printed_example_modules_match_the_expected_rust() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/concepts/examples");
    let mut paths: Vec<_> = fs::read_dir(examples)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "concept")
        })
        .collect();
    paths.sort();
    assert!(!paths.is_empty());

    let update = std::env::var_os("UPDATE_EXPECTED").is_some();
    for path in paths {
        let output = Command::new(env!("CARGO_BIN_EXE_codegen"))
            .arg(&path)
            .output()
            .unwrap();
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr)
        );
        let actual = String::from_utf8(output.stdout).unwrap();
        let expected = path.with_extension("rs.expected");
        if update {
            fs::write(&expected, &actual).unwrap();
        } else {
            let saved = fs::read_to_string(&expected).unwrap_or_default();
            assert_eq!(actual, saved, "{}", expected.display());
        }
    }
}
