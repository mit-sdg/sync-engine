#![cfg(target_os = "linux")]

use std::{
    fs::OpenOptions,
    io::{self, Write, pipe},
    os::fd::AsRawFd,
    process::Command,
    thread,
    time::{Duration, Instant},
};

#[test]
fn invalid_settings_exit_with_a_full_stderr_pipe() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tasks-serve"));
    command.env("TASKS_BIND", "invalid");
    let output = command.output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("TASKS_BIND: invalid value"));

    let (_reader, writer) = pipe().unwrap();
    // Set nonblocking on a separate open description, leaving child stderr blocking.
    let mut fill = OpenOptions::new()
        .write(true)
        .open(format!("/proc/self/fd/{}", writer.as_raw_fd()))
        .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()
        .unwrap();
    let _entered = runtime.enter();
    let _nonblocking =
        tokio::net::unix::pipe::Sender::from_file(fill.try_clone().unwrap()).unwrap();
    for bytes in [&[b'x'; 4096][..], b"x"] {
        loop {
            match fill.write(bytes) {
                Ok(n) => assert!(n > 0),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => panic!("{error}"),
            }
        }
    }

    let mut child = command.stderr(writer).spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert_eq!(status.code(), Some(1));
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            child.wait().unwrap();
            panic!("tasks server did not exit with stderr blocked");
        }
        thread::sleep(Duration::from_millis(10));
    }
}
