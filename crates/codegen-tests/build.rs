#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{env, fs, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    match generate() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn generate() -> Result<(), String> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env::var("OUT_DIR").map_err(|error| error.to_string())?);
    let fixtures = manifest.join("../../fixtures");
    codegen::build_app(
        &fixtures.join("concepts/examples"),
        &fixtures.join("apps/examples/Blog.app"),
        &fixtures.join("compositions/examples/blog"),
        &out,
        |_| {},
    )?;
    let concepts = manifest.join("concepts");
    codegen::build(&concepts.join("fixtures"), &out.join("fixtures"))?;

    for edition in ["old", "new"] {
        codegen::build(
            &concepts.join("persistence").join(edition),
            &out.join("persistence").join(edition),
        )?;
    }

    let path = concepts.join("diagnostics/ContainmentChecks.concept");
    println!("cargo:rerun-if-changed={}", path.display());
    let mut warnings = Vec::new();
    let source = codegen::file(&path, |warning| warnings.push(warning.to_owned()))?;
    if warnings.len() != 1
        || !warnings[0]
            .ends_with("This sentence forces every member of `Tasks` into its `Done` subset.")
    {
        return Err(format!("Unexpected containment diagnostics: {warnings:?}"));
    }
    fs::write(out.join("containment_checks.rs"), source).map_err(|error| error.to_string())
}
