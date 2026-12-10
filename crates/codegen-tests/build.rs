#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{env, path::PathBuf, process::ExitCode};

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
    let manifest =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").map_err(|error| error.to_string())?);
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

    Ok(())
}
