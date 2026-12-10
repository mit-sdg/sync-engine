use std::{path::Path, process::Command};

#[test]
fn independent_bun_reader_and_dump_agree_on_the_documented_fixture() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixture = tests.join("fixtures/transition");
    let independent = Command::new("bun")
        .arg(tests.join("read-format.mjs"))
        .arg(&fixture)
        .output()
        .unwrap();
    assert!(independent.status.success(), "{independent:?}");
    let dump = Command::new(env!("CARGO_BIN_EXE_persistence"))
        .arg("dump")
        .arg(fixture)
        .output()
        .unwrap();
    assert!(dump.status.success(), "{dump:?}");
    assert_eq!(independent.stdout, dump.stdout);
    assert_eq!(
        dump.stdout,
        include_bytes!("fixtures/transition/expected.json")
    );
}

#[test]
fn inspection_shows_order_edits_through_the_requested_sequence() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/transition");
    let run = |command: &str, args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_persistence"))
            .arg(command)
            .arg(&fixture)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let moved = r#"{"id":"Example.Items~2","before":"Example.Items~1"}"#;
    let log = run("log", &[]);
    assert_eq!(log.lines().count(), 3);
    assert!(log.lines().last().unwrap().contains(moved));
    let checkpoint = r#""checkpoint":[{"block":"Example.Items","counter":1}"#;
    assert!(log.lines().nth(1).unwrap().contains(checkpoint));
    let historical = run("dump", &["--until", "2"]);
    assert!(historical.contains(r#""transitions":[{"sequence":2,"#));
    assert!(historical.contains(checkpoint));
    assert!(historical.contains(r#""orderEdits":[{"sequence":1"#));
    assert!(!historical.contains(moved));
    let verified = run("verify", &["--expect", "3"]);
    assert!(verified.starts_with("Recoverable through sequence 3\n"));
    assert!(verified.lines().nth(2).unwrap().contains(checkpoint));
    assert!(verified.lines().last().unwrap().contains(moved));
}
