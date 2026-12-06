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
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env::var("OUT_DIR").map_err(|error| error.to_string())?);
    codegen::build(&manifest.join("../../concepts/examples"), &out)?;
    codegen::build(&manifest.join("concepts"), &out.join("fixtures"))
}
