#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let result = env::var("OUT_DIR")
        .map_err(|error| error.to_string())
        .and_then(|out| {
            let app = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("app");
            codegen::build_app(
                &app.join("concepts"),
                &app.join("Forum.app"),
                &app.join("compositions"),
                &PathBuf::from(out),
                |warning| println!("cargo:warning={warning}"),
            )
        });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
