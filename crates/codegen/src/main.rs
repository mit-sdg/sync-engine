#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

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
    let source = codegen::file(path, |warning| eprintln!("{warning}"))?;
    print!("{source}");
    Ok(())
}
