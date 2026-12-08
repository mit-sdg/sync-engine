#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

#[allow(
    dead_code,
    reason = "the read-only command shares the journal format with the writer"
)]
mod codec;
#[allow(
    dead_code,
    reason = "the read-only command shares the journal format with the writer"
)]
mod files;
#[allow(
    dead_code,
    reason = "the read-only command shares the journal format with the writer"
)]
mod frame;
mod inspection;
#[allow(dead_code, reason = "the command and writer share journal recovery")]
mod recovery;

fn main() -> std::process::ExitCode {
    match inspection::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
