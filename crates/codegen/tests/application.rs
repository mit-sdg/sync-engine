use std::{fs, path::Path, process::Command};

fn expected(path: &Path, actual: &str) {
    if std::env::var_os("UPDATE_EXPECTED").is_some() {
        fs::write(path, actual).unwrap();
    } else {
        assert_eq!(
            actual,
            fs::read_to_string(path).unwrap(),
            "{}",
            path.display()
        );
    }
}

#[test]
fn the_example_app_and_flow_tree_match_the_snapshots() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let directory = fixtures.join("compositions/examples/blog");
    let rust = codegen::app_file(
        &fixtures.join("concepts/examples"),
        &fixtures.join("apps/examples/Blog.app"),
        &directory,
        |_| {},
    )
    .unwrap();
    expected(&directory.join("app.rs.expected"), &rust);

    let output = Command::new(env!("CARGO_BIN_EXE_codegen"))
        .arg("flow-tree")
        .arg(&directory)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    expected(
        &directory.join("flow-tree.txt"),
        &String::from_utf8(output.stdout).unwrap(),
    );
}
