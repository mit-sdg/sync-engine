use std::{
    io::{BufRead, BufReader, Read, Write},
    sync::{Mutex, mpsc},
    thread,
};

use super::*;
use crate::tests::{App, WAIT};

struct StalledSink {
    entered: Option<mpsc::Sender<()>>,
    release: mpsc::Receiver<()>,
    output: Arc<Mutex<Vec<u8>>>,
    finished: mpsc::Sender<()>,
}

impl Write for StalledSink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if let Some(entered) = self.entered.take() {
            entered.send(()).unwrap();
            self.release.recv_timeout(WAIT).unwrap();
        }
        self.output.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.finished.send(()).unwrap();
        Ok(())
    }
}

#[test]
fn blocked_log_sink_drops_lines_without_blocking_readiness_writer_or_shutdown() {
    let (listening, bound) = mpsc::channel();
    let (entered, blocked) = mpsc::channel();
    let (unblock, release) = mpsc::channel();
    let (finished, flushed) = mpsc::channel();
    let (shutdown, stop) = tokio::sync::oneshot::channel();
    let (stopped, done) = mpsc::channel();
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = StalledSink {
        entered: Some(entered),
        release,
        output: output.clone(),
        finished,
    };
    let server = thread::spawn(move || {
        stopped
            .send(serve_with_log(
                |_, _, _| Ok(App::default()),
                Contract::new("/api").expose(
                    crate::tests::App::requests()
                        .iter()
                        .map(|request| request.address),
                ),
                Settings {
                    bind: ([127, 0, 0, 1], 0).into(),
                    on_listening: Box::new(move |addr, _| listening.send(addr).unwrap()),
                    ..Settings::default()
                },
                async {
                    let _ = stop.await;
                },
                sink,
            ))
            .unwrap();
    });
    let addr = bound.recv_timeout(WAIT).unwrap();
    let mut socket = std::net::TcpStream::connect(addr).unwrap();
    socket.set_read_timeout(Some(WAIT)).unwrap();
    let mut request = |text: &str| {
        socket.write_all(text.as_bytes()).unwrap();
        let mut read = BufReader::new(&socket);
        let mut line = String::new();
        read.read_line(&mut line).unwrap();
        let status = line
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse::<u16>()
            .unwrap();
        let mut length = None;
        loop {
            line.clear();
            assert!(read.read_line(&mut line).unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            if let Some(value) = line.strip_prefix("content-length: ") {
                length = Some(value.trim().parse::<usize>().unwrap());
            }
        }
        read.read_exact(&mut vec![0; length.unwrap()]).unwrap();
        status
    };
    let ready = "GET /health/ready HTTP/1.1\r\nHost: localhost\r\n\r\n";
    let deadline = time::Instant::now() + WAIT;
    let mut attempts = 1;
    while request(ready) != 200 {
        assert!(time::Instant::now() < deadline);
        attempts += 1;
    }
    blocked.recv_timeout(WAIT).unwrap();
    for _ in 0..300 {
        assert_eq!(request(ready), 200);
    }
    assert_eq!(
        request(
            "POST /api/fault HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 4\r\n\r\nnull"
        ),
        500
    );
    shutdown.send(()).unwrap();
    done.recv_timeout(WAIT).unwrap().unwrap();
    unblock.send(()).unwrap();
    flushed.recv_timeout(WAIT).unwrap();
    server.join().unwrap();
    let output = String::from_utf8(output.lock().unwrap().clone()).unwrap();
    let dropped: usize = output
        .lines()
        .filter_map(|line| line.strip_prefix("HTTP log lines dropped="))
        .map(|count| count.parse::<usize>().unwrap())
        .sum();
    assert!(dropped > 0);
    let lines = output
        .lines()
        .filter(|line| !line.starts_with("HTTP log lines dropped="))
        .count();
    assert_eq!(lines + dropped, attempts + 302);
}

thread_local! {
    static PANIC_ON_CONNECTION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(super) fn check_connection_panic() {
    assert!(
        !PANIC_ON_CONNECTION.replace(false),
        "test connection failure"
    );
}

#[test]
fn a_connection_panic_leaves_the_listener_ready() {
    let (listening, bound) = mpsc::channel();
    let (shutdown, stop) = oneshot::channel();
    let (unblock, release) = mpsc::channel();
    let (finished, flushed) = mpsc::channel();
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = StalledSink {
        entered: None,
        release,
        output: output.clone(),
        finished,
    };
    let server = thread::spawn(move || {
        serve_with_log(
            |_, _, _| Ok(App::default()),
            Contract::new("/api").expose(
                crate::tests::App::requests()
                    .iter()
                    .map(|request| request.address),
            ),
            Settings {
                bind: ([127, 0, 0, 1], 0).into(),
                on_listening: Box::new(move |addr, writer| {
                    PANIC_ON_CONNECTION.set(true);
                    listening.send((addr, writer)).unwrap();
                }),
                ..Settings::default()
            },
            async {
                let _ = stop.await;
            },
            sink,
        )
    });
    let (addr, writer) = bound.recv_timeout(WAIT).unwrap();
    let deadline = time::Instant::now() + WAIT;
    while !writer.started() {
        assert!(time::Instant::now() < deadline);
        thread::yield_now();
    }
    let mut socket = std::net::TcpStream::connect(addr).unwrap();
    socket.set_read_timeout(Some(WAIT)).unwrap();
    assert_eq!(socket.read(&mut [0]).unwrap(), 0);

    let mut socket = std::net::TcpStream::connect(addr).unwrap();
    socket.set_read_timeout(Some(WAIT)).unwrap();
    socket
        .write_all(b"GET /health/ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut reply = String::new();
    socket.read_to_string(&mut reply).unwrap();
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");

    shutdown.send(()).unwrap();
    server.join().unwrap().unwrap();
    drop(unblock);
    flushed.recv_timeout(WAIT).unwrap();
    let output = output.lock().unwrap();
    assert!(String::from_utf8_lossy(&output).contains("HTTP connection task failed"));
}
