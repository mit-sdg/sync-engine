use std::{
    io::{BufRead, BufReader, Read, Write},
    sync::{Mutex, mpsc},
    thread,
};

use super::*;
use crate::tests::{App, WAIT, runtime};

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
                Contract::new("/api"),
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

#[test]
fn a_connection_task_panic_is_observed_as_a_server_failure() {
    runtime().block_on(async {
        let (log, logged) = Log::start(io::sink()).unwrap();
        let writer = writer::spawn(
            |_, _, _| Ok(App::default()),
            1,
            writer::Sources::new(Box::new(|| 0), Box::new(|| Ok(0))),
            log.clone(),
        )
        .unwrap();
        let http = Http {
            contract: Contract::new("/api").checked::<App>().unwrap(),
            session: None,
            origins: Vec::new(),
            credentials: false,
            body_limit: 100,
            json_value_limit: 20,
            body_timeout: WAIT,
            queue_timeout: WAIT,
            writer: writer.handle,
            trace: AtomicU64::new(0),
            log,
            connection_failed: AtomicBool::new(false),
        };
        let deadline = time::Instant::now() + WAIT;
        while !http.ready() {
            assert!(time::Instant::now() < deadline);
            tokio::task::yield_now().await;
        }
        let task = tokio::spawn(async { panic!("test connection failure") });
        observe_connection(&http, task.await);
        assert!(!http.ready());
        http.writer.close();
        writer.done.await.unwrap().unwrap();
        writer.thread.join().unwrap();
        drop(http);
        logged.await.unwrap();
    });
}
