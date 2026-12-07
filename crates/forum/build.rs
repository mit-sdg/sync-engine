#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let result = env::var("OUT_DIR")
        .map_err(|error| error.to_string())
        .and_then(|out| {
            let concepts =
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../apps/forum/concepts");
            codegen::build(&concepts, &PathBuf::from(out))
        });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
