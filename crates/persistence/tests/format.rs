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
