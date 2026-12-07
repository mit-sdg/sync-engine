use std::{
    fs,
    path::PathBuf,
    process::{self, Command},
    time::SystemTime,
};

struct Directory(PathBuf);

impl Directory {
    fn new() -> Self {
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("codegen-{}-{stamp}", process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn source(name: &str) -> String {
    format!(
        "concept {name}\n\npurpose\n  Test generation.\n\nprinciple\n  A thing exists.\n\nstate\n  a set of Things\n\nactions\n  act ()\n"
    )
}

#[test]
fn the_next_build_removes_only_previous_outputs() {
    let dir = Directory::new();
    let concepts = dir.0.join("concepts");
    let out = dir.0.join("out");
    fs::create_dir(&concepts).unwrap();
    fs::write(concepts.join("Billing.concept"), source("Billing")).unwrap();
    fs::write(concepts.join("Sharing.concept"), source("Sharing")).unwrap();
    codegen::build(&concepts, &out).unwrap();
    assert!(out.join("billing.rs").is_file());
    assert!(out.join("sharing.rs").is_file());
    fs::write(out.join("handwritten.rs"), "leave me alone").unwrap();
    fs::remove_file(concepts.join("Billing.concept")).unwrap();
    codegen::build(&concepts, &out).unwrap();
    assert!(!out.join("billing.rs").exists());
    assert!(out.join("sharing.rs").is_file());
    assert_eq!(
        fs::read_to_string(out.join("handwritten.rs")).unwrap(),
        "leave me alone"
    );
}

#[test]
fn print_is_the_same_includable_sessioning_file_that_the_build_writes() {
    let dir = Directory::new();
    let concepts = dir.0.join("concepts");
    let out = dir.0.join("out");
    fs::create_dir(&concepts).unwrap();
    let input = concepts.join("Sessioning.concept");
    let example = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/concepts/examples/Sessioning.concept");
    fs::copy(example, &input).unwrap();
    codegen::build(&concepts, &out).unwrap();
    let print = Command::new(env!("CARGO_BIN_EXE_codegen"))
        .arg(&input)
        .current_dir(&dir.0)
        .output()
        .unwrap();
    assert!(print.status.success() && print.stderr.is_empty());
    assert_eq!(print.stdout, fs::read(out.join("sessioning.rs")).unwrap());
    let source = String::from_utf8(print.stdout).unwrap();
    assert!(source.contains("handwritten `values`"));
    assert!(source.contains("use super::values;"));
}

#[test]
fn build_and_print_reject_a_mismatched_file_stem() {
    let dir = Directory::new();
    let input = dir.0.join("Billing.concept");
    fs::write(&input, source("Shipping")).unwrap();
    let out = dir.0.join("out");
    let failure = codegen::build(&dir.0, &out).unwrap_err();
    assert!(
        failure.contains("Billing.concept") && failure.contains("Shipping"),
        "{failure}"
    );
    assert!(!out.exists());
    let print = Command::new(env!("CARGO_BIN_EXE_codegen"))
        .arg(&input)
        .output()
        .unwrap();
    assert!(!print.status.success());
    assert_eq!(String::from_utf8(print.stderr).unwrap().trim(), failure);
}
