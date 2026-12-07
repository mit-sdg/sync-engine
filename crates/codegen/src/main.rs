#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::{env, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let warn = |warning: &str| eprintln!("{warning}");
    let result = match (args.next(), args.next(), args.next()) {
        (Some(command), Some(path), None) if command == "flow-tree" => {
            codegen::flow_tree(Path::new(&path), warn).map(|tree| print!("{tree}"))
        }
        (Some(path), None, None) => {
            codegen::file(Path::new(&path), warn).map(|source| print!("{source}"))
        }
        _ => {
            eprintln!("Usage: cargo run -p codegen -- <file.concept> | flow-tree <app dir>");
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
