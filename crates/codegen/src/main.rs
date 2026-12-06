#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod errors;
mod input;

use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let Some(path) = args.next().filter(|_| args.next().is_none()) else {
        eprintln!("Usage: cargo run -p codegen -- <file.concept>");
        return ExitCode::FAILURE;
    };
    match print(Path::new(&path)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn print(path: &Path) -> Result<(), String> {
    let input = input::read(path)?;
    for warning in input.warnings {
        eprintln!("{warning}");
    }
    let concept = input.concept?;
    print!(
        "{}",
        concept.with_purpose("///", &codegen::generate(&concept.schema))
    );
    Ok(())
}
