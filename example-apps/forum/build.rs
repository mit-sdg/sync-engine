#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let result = env::var("OUT_DIR")
        .and_then(|out| Ok((out, env::var("CARGO_MANIFEST_DIR")?)))
        .map_err(|error| error.to_string())
        .and_then(|(out, manifest)| {
            let manifest = PathBuf::from(manifest);
            let app = manifest.join("app");
            let out = PathBuf::from(out);
            codegen::build_app(
                &app.join("concepts"),
                &app.join("Forum.app"),
                &app.join("compositions"),
                &out,
                |warning| println!("cargo:warning={warning}"),
            )?;
            for edition in ["old", "new"] {
                codegen::build(
                    &manifest.join("tests/persistence_schema").join(edition),
                    &out.join("persistence_schema").join(edition),
                )?;
            }
            Ok(())
        });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
