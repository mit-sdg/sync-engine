use std::{fs, path::Path, process::Command};

#[test]
fn an_error_fails_the_build_with_the_readers_message() {
    let bad = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/concepts/bad");
    let path = bad.join("sections-missing-header.concept");
    let source = fs::read_to_string(&path).unwrap();
    let reading = concept::read(&source);
    let diagnostic = &reading.diagnostics[0];
    assert_eq!(diagnostic.kind, concept::Kind::MissingHeader);
    let expected = format!(
        "{}:{}:{}: {}",
        path.display(),
        diagnostic.at.line,
        diagnostic.at.column,
        diagnostic.message
    );

    // If build tries writing despite the diagnostic, this is not an output directory.
    let error = codegen::build(&bad, &path).unwrap_err();
    assert!(error.lines().any(|line| line == expected), "{error}");

    let output = Command::new(env!("CARGO_BIN_EXE_codegen"))
        .arg(path)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .lines()
            .any(|line| line == expected)
    );
}
