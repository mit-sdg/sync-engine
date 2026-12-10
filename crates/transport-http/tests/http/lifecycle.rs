use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use hyper::Method;
use serde_json::json;
use tokio::task::{JoinSet, spawn_blocking};
use transport_http::{ServeError, Settings};

use super::support::*;

async fn entered(gate: &Arc<Gate>) {
    let gate = Arc::clone(gate);
    spawn_blocking(move || gate.entered()).await.unwrap();
}

fn post_task(
    addr: SocketAddr,
    path: &'static str,
    input: serde_json::Value,
) -> tokio::task::JoinHandle<Answered> {
    tokio::spawn(post(addr, path, input))
}

async fn first<T: Send + 'static>(tasks: &mut JoinSet<T>) -> T {
    tokio::time::timeout(WAIT, tasks.join_next())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
}

#[test]
fn health_is_live_during_startup_and_ready_afterward() {
    run(async {
        let startup = Arc::new(Gate::default());
        let server = Server::start(
            settings(),
            Hooks {
                startup: Some(startup.clone()),
                ..Hooks::default()
            },
        );
        entered(&startup).await;
        let live = get(server.addr, "/health/live").await;
        assert_eq!(live.status, 200);
        let ready = get(server.addr, "/health/ready").await;
        ready.error(503, "Unavailable");
        assert_eq!(ready.headers["retry-after"], "1");
        for (path, get) in [("/health/live", live), ("/health/ready", ready)] {
            let head = send(server.addr, Method::HEAD, path, &[], "").await;
            assert_eq!(head.status, get.status);
            assert_eq!(head.headers["content-type"], get.headers["content-type"]);
            assert_eq!(
                head.headers.get("retry-after"),
                get.headers.get("retry-after")
            );
            assert!(head.body.is_null());
        }
        let early = post(server.addr, "register", json!({"name": "too early"})).await;
        early.error(503, "Unavailable");
        assert_eq!(early.headers["retry-after"], "1");
        startup.release();
        server.ready().await;
        let head = send(server.addr, Method::HEAD, "/health/ready", &[], "").await;
        assert_eq!(head.status, 200);
        assert_eq!(head.headers["content-type"], "application/json");
        assert!(!head.headers.contains_key("retry-after"));
        assert!(head.body.is_null());
        server.finish().unwrap();
    });
}

#[test]
fn seed_source_failure_stops_serving() {
    run(async {
        let mut initialized = false;
        let server = Server::start(
            Settings {
                seed: Box::new(move || {
                    if std::mem::replace(&mut initialized, true) {
                        Err(std::io::Error::other("seed unavailable"))
                    } else {
                        Ok(0)
                    }
                }),
                ..settings()
            },
            Hooks::default(),
        );
        server.ready().await;
        let fault = post(server.addr, "postCount", json!({})).await;
        assert_eq!(fault.status, 500);
        assert_eq!(
            fault.body,
            json!({"error": "InternalError", "trace": "http-0"})
        );
        wait_closed(server.addr).await;
        assert!(
            matches!(server.finish(), Err(ServeError::Io(error)) if error.to_string() == "seed unavailable")
        );
    });
}

#[test]
fn startup_fault_is_returned_to_serve() {
    run(async {
        let server = Server::launch(
            settings(),
            routes::<codegen_tests::blog::App>("/api"),
            |_, _, _| Err::<codegen_tests::blog::App, _>(engine::Fault::execution("startup test")),
        );
        assert!(
            matches!(server.finish(), Err(ServeError::Startup(message)) if message.contains("startup test"))
        );
    });
}

#[test]
fn flow_inputs_are_monotonic_and_each_after_reaction_gets_a_seed() {
    run(async {
        let mut clock = [100, 90, 110, 80, 120, 70, 130, 60].into_iter();
        let mut seed = 0;
        let server = Server::start(
            Settings {
                clock: Box::new(move || clock.next().unwrap_or(0)),
                seed: Box::new(move || {
                    seed += 1;
                    Ok(seed)
                }),
                ..settings()
            },
            Hooks::default(),
        );
        server.ready().await;
        let addr = server.addr;
        let author = register(addr, "ari").await;
        let made = post(
            addr,
            "createPost",
            json!({"author":author,"body":"fail after"}),
        )
        .await;
        assert_eq!(made.status, 200);
        assert_eq!(
            server
                .writer
                .run_shared(|_, now, seed| (now, seed))
                .unwrap(),
            (130, 8)
        );
        let inputs = post(addr, "flowInputs", json!({})).await;
        assert_eq!(
            inputs.body,
            json!({"now":130,"after":[[110,4],[120,5],[120,6],[130,7]]})
        );
        let names = post(addr, "topicNames", json!({})).await;
        assert!(
            names
                .body
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["name"] == "After failure")
        );
        assert!(
            !names
                .body
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["name"] == "Transient")
        );
        server.finish().unwrap();
    });
}

#[test]
fn errors_report_commit_conventions_and_app_fault_traces() {
    run(async {
        let server = Server::start(settings(), Hooks::default());
        server.ready().await;
        let addr = server.addr;
        let author = register(addr, "ari").await;
        post(
            addr,
            "discardAfterEnqueue",
            json!({"author":author,"body":"discarded"}),
        )
        .await
        .error(409, "DeliberateRejection");
        let committed = post(
            addr,
            "rejectAfterEnqueue",
            json!({"author":author,"body":"committed"}),
        )
        .await;
        assert_eq!(committed.status, 409);
        assert_eq!(
            committed.body,
            json!({"error":"DeliberateRejection","committed":true})
        );
        assert_eq!(post(addr, "postCount", json!({})).await.body, 1);
        post(
            addr,
            "editPost",
            json!({"post":"Posting.Posts~999","body":"absent"}),
        )
        .await
        .error(404, "PostNotFound");
        let names = post(addr, "topicNames", json!({})).await;
        let other = names
            .body
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == "Other")
            .unwrap();
        let fault = post(
            addr,
            "renameAndReject",
            json!({"category":other["category"]}),
        )
        .await;
        assert_eq!(fault.status, 500);
        assert_eq!(fault.body["error"], "InternalError");
        let trace = fault.body["trace"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap();
        assert_eq!(
            post(addr, "traceExists", json!({"id":trace})).await.body,
            true
        );
        assert!(
            post(addr, "topicNames", json!({}))
                .await
                .body
                .as_array()
                .unwrap()
                .contains(other)
        );
        server.finish().unwrap();
    });
}

#[test]
fn shutdown_stops_accepting_and_drains_queued_requests_and_after_runs() {
    run(async {
        let gate = Arc::new(Gate::default());
        let seeds = Arc::new(AtomicU64::new(0));
        let counter = seeds.clone();
        let mut server = Server::start(
            Settings {
                queue_size: 1,
                seed: Box::new(move || Ok(counter.fetch_add(1, Ordering::Relaxed))),
                ..settings()
            },
            Hooks {
                after: Some(gate.clone()),
                ..Hooks::default()
            },
        );
        server.ready().await;
        let addr = server.addr;
        let author = register(addr, "ari").await;
        let mut stalled = stalled_response(addr).await;
        let created = post_task(addr, "createPost", json!({"author":author,"body":"first"}));
        entered(&gate).await;
        let mut clients = JoinSet::new();
        for body in ["next", "also next"] {
            clients.spawn(post(
                addr,
                "createPost",
                json!({"author":author,"body":body}),
            ));
        }
        first(&mut clients).await.error(503, "Unavailable");
        server.stop_accepting();
        wait_closed(addr).await;
        let parent_replied = created.is_finished();
        let queued_replied = clients.try_join_next();
        gate.release();
        assert!(
            !parent_replied,
            "parent answered while its after run was paused"
        );
        assert!(
            queued_replied.is_none(),
            "queued request answered before it drained"
        );
        assert_eq!(created.await.unwrap().status, 200);
        assert_eq!(first(&mut clients).await.status, 200);
        // Keep the peer open until the server has enforced its shutdown grace.
        spawn_blocking(move || server.finish())
            .await
            .unwrap()
            .unwrap();
        let sent = spawn_blocking(move || std::io::copy(&mut stalled, &mut std::io::sink()))
            .await
            .unwrap()
            .unwrap();
        assert!(sent < 16777218, "the stalled response should be truncated");
        assert_eq!(seeds.load(Ordering::Relaxed), 12); // Startup, register, and two posts with four after runs each.
    });
}

#[test]
fn a_follow_up_read_sees_after_runs_when_the_parent_answers() {
    run(async {
        let gate = Arc::new(Gate::default());
        let server = Server::start(
            settings(),
            Hooks {
                after: Some(gate.clone()),
                ..Hooks::default()
            },
        );
        server.ready().await;
        let addr = server.addr;
        let author = register(addr, "ari").await;
        let mut created = tokio::spawn(post(
            addr,
            "createPost",
            json!({"author":author,"body":"fail after"}),
        ));
        entered(&gate).await;
        let early = tokio::time::timeout(Duration::from_millis(50), &mut created).await;
        gate.release();
        assert!(
            early.is_err(),
            "parent answered while its after run was paused"
        );
        assert_eq!(created.await.unwrap().status, 200);
        let names = post(addr, "topicNames", json!({})).await;
        assert!(
            names
                .body
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["name"] == "After failure")
        );
        server.finish().unwrap();
    });
}

#[test]
fn disconnect_after_commit_keeps_the_post_and_runs_after() {
    run(async {
        let gate = Arc::new(Gate::default());
        let server = Server::start(
            settings(),
            Hooks {
                after_commit: Some(gate.clone()),
                ..Hooks::default()
            },
        );
        server.ready().await;
        let addr = server.addr;
        let author = register(addr, "ari").await;
        let body = json!({"author":author,"body":"fail after"}).to_string();
        let mut socket = TcpStream::connect(addr).unwrap();
        write!(socket, "POST /api/createPost HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        entered(&gate).await;
        drop(socket);
        gate.release();
        assert_eq!(post(addr, "postCount", json!({})).await.body, 1);
        assert!(
            post(addr, "topicNames", json!({}))
                .await
                .body
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["name"] == "After failure")
        );
        server.finish().unwrap();
    });
}

#[test]
fn writer_death_answers_waiters_and_stops_accepting() {
    run(async {
        let gate = Arc::new(Gate::default());
        let server = Server::start(
            Settings {
                queue_size: 1,
                ..settings()
            },
            Hooks {
                panic: Some(gate.clone()),
                ..Hooks::default()
            },
        );
        server.ready().await;
        let addr = server.addr;
        let dying = post_task(addr, "panic", json!({}));
        entered(&gate).await;
        let mut clients = JoinSet::new();
        for name in ["queued 1", "queued 2"] {
            clients.spawn(post(addr, "register", json!({"name": name})));
        }
        first(&mut clients).await.error(503, "Unavailable");
        gate.release();
        for fault in [dying.await.unwrap(), first(&mut clients).await] {
            assert_eq!(fault.status, 500);
            assert_eq!(fault.body["error"], "InternalError");
            assert!(fault.body["trace"].is_string());
        }
        wait_closed(addr).await;
        assert!(matches!(server.finish(), Err(ServeError::WriterStopped)));
    });
}

#[test]
fn concurrent_mixed_requests_all_answer_and_agree_with_final_state() {
    run(async {
        let server = Server::start(
            Settings {
                queue_size: 256,
                ..settings()
            },
            Hooks::default(),
        );
        server.ready().await;
        let addr = server.addr;
        let author = register(addr, "ari").await;
        let mut requests = JoinSet::new();
        for index in 0..180 {
            let author = author.clone();
            requests.spawn(async move {
                let payload = json!({"author":author,"body":format!("body {index}")});
                let answer = match index % 6 {
                    0 => post(addr, "createPost", payload).await,
                    1 => post(addr, "rejectAfterEnqueue", payload).await,
                    2 => post(addr, "discardAfterEnqueue", payload).await,
                    3 => post(addr, "postCount", json!({})).await,
                    4 => {
                        post(
                            addr,
                            "createPost",
                            json!({"author":"Accounting.Users~999","body":"bad author"}),
                        )
                        .await
                    }
                    _ => {
                        send(
                            addr,
                            Method::POST,
                            "/api/createPost",
                            &[("content-type", "application/json")],
                            "{",
                        )
                        .await
                    }
                };
                (index, answer)
            });
        }
        let mut kept = 0;
        let mut posts = Vec::new();
        for _ in 0..180 {
            let (index, answer) = first(&mut requests).await;
            match index % 6 {
                0 => {
                    assert_eq!(answer.status, 200, "{answer:?}");
                    kept += 1;
                    posts.push((answer.body["post"].clone(), format!("body {index}")));
                }
                1 => {
                    assert_eq!(answer.status, 409, "{answer:?}");
                    assert_eq!(
                        answer.body,
                        json!({"error":"DeliberateRejection","committed":true})
                    );
                    kept += 1;
                }
                2 => answer.error(409, "DeliberateRejection"),
                3 => {
                    assert_eq!(answer.status, 200);
                    assert!(answer.body.as_u64().unwrap() <= 60);
                }
                4 => answer.error(409, "UnknownAuthor"),
                _ => answer.error(400, "BadInput"),
            }
        }
        assert_eq!(post(addr, "postCount", json!({})).await.body, kept);
        for (post_id, body) in posts {
            let read = post(addr, "readPost", json!({"post":post_id})).await;
            assert_eq!(read.body["body"], body);
        }
        server.finish().unwrap();
    });
}

#[cfg(unix)]
#[test]
fn sigterm_stops_the_server_and_request_logs_omit_secrets() {
    use std::{
        future::pending,
        process::{Command, Stdio},
    };
    use transport_http::serve;

    const CHILD: &str = "TRANSPORT_HTTP_SIGNAL_TEST";
    if std::env::var_os(CHILD).is_some() {
        let settings = Settings {
            bind: ([127, 0, 0, 1], 0).into(),
            on_listening: Box::new(|addr, _| println!("listening {addr}")),
            clock: Box::new(|| 2),
            seed: Box::new(|| Ok(3)),
            ..settings()
        };
        let result = serve(
            |now, seed, entropy| Fixture::start(Hooks::default(), now, seed, entropy),
            contract(),
            settings,
            pending(),
        );
        result.unwrap();
        return;
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "lifecycle::sigterm_stops_the_server_and_request_logs_omit_secrets",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (report, bound) = std::sync::mpsc::channel();
    let stdout = child.stdout.take().unwrap();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            if let Some(addr) = line.unwrap().strip_prefix("listening ") {
                report.send(addr.parse::<SocketAddr>().unwrap()).unwrap();
            }
        }
    });
    let addr = bound.recv_timeout(WAIT).unwrap_or_else(|err| {
        let _ = child.kill();
        child.wait().unwrap();
        panic!("{err}");
    });
    run(async {
        while get(addr, "/health/ready").await.status != 200 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let answer = send(
            addr,
            Method::POST,
            "/api/register?secret=query-secret",
            &[
                ("cookie", "__Host-session=cookie-secret"),
                ("content-type", "application/json"),
            ],
            r#"{"name":"body-secret"}"#,
        )
        .await;
        assert_eq!(answer.status, 200);
        let path = format!("/api/{}-omitted-tail", "x".repeat(4096));
        send(
            addr,
            Method::POST,
            &path,
            &[("content-type", "application/json")],
            "{}",
        )
        .await
        .error(404, "NotFound");
        let fault = post(addr, "register", json!({"name":"blocked"})).await;
        assert_eq!(fault.status, 500);
        let trace = fault.body["trace"].as_str().unwrap().to_owned();
        assert!(
            Command::new("kill")
                .args(["-TERM", &child.id().to_string()])
                .status()
                .unwrap()
                .success()
        );
        wait_closed(addr).await;
        let output = spawn_blocking(move || child.wait_with_output().unwrap())
            .await
            .unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{stderr}");
        for secret in [
            "cookie-secret",
            "query-secret",
            "body-secret",
            "omitted-tail",
        ] {
            assert!(!stderr.contains(secret), "{stderr}");
        }
        let logged_path = format!("method=POST path=\"{}\" status=404", &path[..256]);
        assert!(
            stderr.lines().any(|line| line.starts_with(&logged_path)),
            "{stderr}"
        );
        let lines = stderr
            .lines()
            .filter(|line| line.starts_with("method=POST path=\"/api/register\""))
            .collect::<Vec<_>>();
        assert_eq!(lines.len(), 2, "{stderr}");
        assert!(
            lines[0].starts_with(
                "method=POST path=\"/api/register\" status=200 code=\"-\" duration_ms="
            ),
            "{stderr}"
        );
        assert!(lines[0].ends_with(" trace=-"), "{stderr}");
        assert!(
            lines[1].contains("status=500 code=\"InternalError\""),
            "{stderr}"
        );
        assert!(
            lines[1].ends_with(&format!("trace={trace}"))
                && stderr.lines().any(|line| line
                    == format!(
                        "application fault trace={trace} request=\"register\" now=2 seed=3"
                    )),
            "{stderr}"
        );
    });
}

#[cfg(target_os = "linux")]
#[test]
fn writer_panic_exits_with_a_full_stderr_pipe() {
    use std::{
        fs::OpenOptions,
        future::pending,
        io::{self, pipe},
        os::fd::AsRawFd,
        process::{Command, Stdio},
        time::Instant,
    };
    use transport_http::{install_panic_hook, serve};

    const CHILD: &str = "TRANSPORT_HTTP_PANIC_TEST";
    if std::env::var_os(CHILD).is_some() {
        install_panic_hook();
        let result = serve(
            |now, seed, entropy| Fixture::start(Hooks::default(), now, seed, entropy),
            contract(),
            Settings {
                bind: ([127, 0, 0, 1], 0).into(),
                on_listening: Box::new(|addr, _| println!("{addr}")),
                ..settings()
            },
            pending(),
        );
        std::process::exit(if matches!(result, Err(ServeError::WriterStopped)) {
            17
        } else {
            1
        });
    }

    let (_reader, writer) = pipe().unwrap();
    // A separate open description keeps the child's stderr blocking.
    run(async {
        let mut fill = OpenOptions::new()
            .write(true)
            .open(format!("/proc/self/fd/{}", writer.as_raw_fd()))
            .unwrap();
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
    });
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "lifecycle::writer_panic_exits_with_a_full_stderr_pipe",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(writer)
        .spawn()
        .unwrap();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (report, bound) = std::sync::mpsc::channel();
        let stdout = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Ok(addr) = line.parse::<SocketAddr>() {
                    let _ = report.send(addr);
                    break;
                }
            }
        });
        let addr = bound.recv_timeout(WAIT).unwrap();
        run(async {
            while get(addr, "/health/ready").await.status != 200 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            let fault = post(addr, "panic", json!({})).await;
            assert_eq!(fault.status, 500);
            assert_eq!(fault.body["error"], "InternalError");
            wait_closed(addr).await;
        });
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert_eq!(status.code(), Some(17));
                break;
            }
            assert!(
                Instant::now() < deadline,
                "server stayed alive after writer panic"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }));
    if let Err(panic) = result {
        let _ = child.kill();
        let _ = child.wait();
        std::panic::resume_unwind(panic);
    }
}

#[test]
fn in_process_setup_runs_on_the_writer_and_is_visible_over_http() {
    use codegen_tests::accounting;
    use engine::{
        Reply, Served,
        wire::{Value, Wire, object_from},
    };
    use transport_http::RunError;

    run(async {
        let server = Server::start(settings(), Hooks::default());
        server.ready().await;
        let writer = server.writer.clone();
        let caller = std::thread::current().id();
        let nested = writer.clone();
        let (author, writer_thread) = writer
            .run(move |app, now, seed| {
                assert_eq!(nested.run(|_, _, _| ()), Err(RunError::Reentrant));
                let author = app
                    .blog()
                    .without_reactions(now, seed, |direct| {
                        direct
                            .accounting
                            .register(accounting::values::Name("seeded".into()))
                    })
                    .unwrap();
                (author.encode(app.wire()), std::thread::current().id())
            })
            .unwrap();
        assert_ne!(writer_thread, caller);
        let Value::String(author_json) = &author else {
            panic!("expected an identity")
        };
        let reply = post(
            server.addr,
            "createPost",
            json!({"author":author_json,"body":"HTTP post"}),
        )
        .await;
        assert_eq!(reply.status, 200);
        assert_eq!(
            post(server.addr, "readPost", json!({"post":reply.body["post"]}))
                .await
                .body["body"],
            "HTTP post"
        );

        writer
            .run(move |app, now, seed| {
                let create = codegen_tests::blog::App::requests()
                    .iter()
                    .find(|request| request.name == "createPost")
                    .unwrap();
                let input = object_from([
                    ("author", author),
                    ("body", Value::String("fail after".into())),
                ]);
                assert!(matches!(
                    create.run(app.blog(), now, seed, &input),
                    Reply::Answered(_)
                ));
            })
            .unwrap();
        let names = post(server.addr, "topicNames", json!({})).await;
        assert!(
            names
                .body
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["name"] == "After failure")
        );
        assert_eq!(post(server.addr, "postCount", json!({})).await.body, 2);
        server.finish().unwrap();
        assert_eq!(writer.run(|_, _, _| ()), Err(RunError::Unavailable));
    });
}

#[test]
fn in_process_work_shares_queue_capacity_and_drains_at_shutdown() {
    use transport_http::RunError;

    run(async {
        let gate = Arc::new(Gate::default());
        let mut server = Server::start(
            Settings {
                queue_size: 1,
                ..settings()
            },
            Hooks {
                after_commit: Some(gate.clone()),
                ..Hooks::default()
            },
        );
        server.ready().await;
        let addr = server.addr;
        let author = register(addr, "ari").await;
        let running = post_task(addr, "createPost", json!({"author":author,"body":"first"}));
        entered(&gate).await;

        let mut callers = JoinSet::new();
        for _ in 0..2 {
            let writer = server.writer.clone();
            callers.spawn_blocking(move || writer.run(|_, _, _| 42));
        }
        assert_eq!(first(&mut callers).await, Err(RunError::Full));
        post(addr, "postCount", json!({}))
            .await
            .error(503, "Unavailable");
        server.stop_accepting();
        wait_closed(addr).await;
        gate.release();
        assert_eq!(running.await.unwrap().status, 200);
        assert_eq!(first(&mut callers).await, Ok(42));
        server.finish().unwrap();
    });
}

#[test]
fn unsafe_wire_answer_faults_before_committing_generated_request() {
    run(async {
        let now = 123;
        let server = Server::start(
            Settings {
                clock: Box::new(move || now),
                seed: Box::new(|| Ok(42)),
                ..settings()
            },
            Hooks::default(),
        );
        server.ready().await;
        let addr = server.addr;
        let before = post(addr, "topicNames", json!({})).await.body;
        let fault = post(addr, "unsafeChoices", json!({})).await;
        assert_eq!(fault.status, 500);
        assert_eq!(fault.body["error"], "InternalError");
        assert!(fault.body.get("committed").is_none());
        let id = engine::TraceId(fault.body["trace"].as_str().unwrap().parse().unwrap());
        let (kind, replay) = server
            .writer
            .run(move |app, _, _| {
                let trace = engine::Served::trace(app, id).unwrap();
                (trace.kind, trace.replay())
            })
            .unwrap();
        assert_eq!(kind, engine::FaultKind::InvalidWireAnswer);
        assert_eq!(replay, Some(engine::FaultReplay { id, now, seed: 42 }));
        let after = post(addr, "topicNames", json!({})).await.body;
        assert_eq!(after, before);
        let safe = post(
            addr,
            "recordChoices",
            json!({"choices":[9007199254740991i64]}),
        )
        .await;
        assert_eq!(safe.status, 200);
        assert!(
            post(addr, "topicNames", json!({}))
                .await
                .body
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["name"] == "Recorded")
        );
        server.finish().unwrap();
    });
}

fn raw_socket(addr: SocketAddr, request: &str) -> BufReader<TcpStream> {
    let mut socket = TcpStream::connect(addr).unwrap();
    socket.set_read_timeout(Some(WAIT)).unwrap();
    socket.write_all(request.as_bytes()).unwrap();
    BufReader::new(socket)
}

fn response_head(socket: &mut BufReader<TcpStream>) -> String {
    let mut head = String::new();
    loop {
        let start = head.len();
        assert!(socket.read_line(&mut head).unwrap() > 0, "{head}");
        if &head[start..] == "\r\n" {
            return head;
        }
    }
}

async fn stalled_response(addr: SocketAddr) -> BufReader<TcpStream> {
    spawn_blocking(move || {
        let mut socket = raw_socket(addr, "POST /api/largeReply HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}");
        let head = response_head(&mut socket);
        assert!(head.starts_with("HTTP/1.1 200") && head.contains("content-length: 16777218"), "{head}");
        socket
    }).await.unwrap()
}

#[test]
fn response_deadline_releases_the_only_admission_slot() {
    run(async {
        let server = Server::start(
            Settings {
                connection_limit: 1,
                response_timeout: Duration::from_millis(250),
                ..settings()
            },
            Hooks::default(),
        );
        server.ready().await;
        let addr = server.addr;
        let mut stalled = stalled_response(addr).await;
        let health = tokio::time::timeout(Duration::from_secs(3), get(addr, "/health/ready"))
            .await
            .expect("the stalled response held the only admission slot");
        assert_eq!(health.status, 200);
        spawn_blocking(move || {
            let bytes = std::io::copy(&mut stalled, &mut std::io::sink()).unwrap();
            assert!(bytes < 16777218, "the stalled response should be truncated");
        })
        .await
        .unwrap();
        server.finish().unwrap();
    });
}

#[test]
fn admits_mixed_connections_only_when_a_slot_opens() {
    run(async {
        let server = Server::start(
            Settings {
                connection_limit: 3,
                ..settings()
            },
            Hooks::default(),
        );
        server.ready().await;
        let addr = server.addr;
        let stalled = stalled_response(addr).await;
        let upload = spawn_blocking(move || {
            let mut socket = raw_socket(addr, "POST /api/echo HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 2\r\nExpect: 100-continue\r\n\r\n");
            assert!(response_head(&mut socket).starts_with("HTTP/1.1 100"));
            socket
        }).await.unwrap();
        let mut keep_alive = spawn_blocking(move || {
            let mut socket = raw_socket(
                addr,
                "GET /health/ready HTTP/1.1\r\nHost: localhost\r\n\r\n",
            );
            assert!(response_head(&mut socket).starts_with("HTTP/1.1 200"));
            let mut body = [0; 2];
            socket.read_exact(&mut body).unwrap();
            assert_eq!(&body, b"{}");
            socket
        })
        .await
        .unwrap();
        let mut extra = raw_socket(
            addr,
            "GET /health/live HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        );
        let mut extra = spawn_blocking(move || response_head(&mut extra));
        assert!(
            tokio::time::timeout(Duration::from_millis(200), &mut extra)
                .await
                .is_err()
        );
        // The admitted keep-alive connection can still dispatch a new request.
        spawn_blocking(move || {
            keep_alive.get_mut().write_all(b"POST /api/echo HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 1\r\nConnection: close\r\n\r\n7").unwrap();
            assert!(response_head(&mut keep_alive).starts_with("HTTP/1.1 200"));
            let mut body = String::new();
            keep_alive.read_to_string(&mut body).unwrap();
            assert_eq!(body, "7");
        }).await.unwrap();
        assert!(extra.await.unwrap().starts_with("HTTP/1.1 200"));
        drop(upload);
        drop(stalled);
        server.finish().unwrap();
    });
}

#[test]
fn malformed_framing_and_unsupported_codings_close_the_connection() {
    run(async {
        let server = Server::start(settings(), Hooks::default());
        server.ready().await;
        for framing in [
            "Content-Length: 2\r\nContent-Length: 3",
            "Transfer-Encoding: gzip",
            "Transfer-Encoding: gzip, chunked",
            "Transfer-Encoding: chunked, chunked",
            "Transfer-Encoding: gzip\r\nTransfer-Encoding: chunked",
        ] {
            let addr = server.addr;
            spawn_blocking(move || {
                let mut socket = raw_socket(addr, &format!(
                    "POST /api/echo HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n{framing}\r\n\r\n"
                ));
                let mut answer = String::new();
                socket.read_to_string(&mut answer).unwrap();
                assert!(answer.starts_with("HTTP/1.1 400"), "{framing}: {answer}");
            }).await.unwrap();
            assert_eq!(get(server.addr, "/health/ready").await.status, 200);
        }
        server.finish().unwrap();
    });
}

#[test]
fn half_closing_while_a_request_runs_ends_the_connection_without_a_reply() {
    run(async {
        let gate = Arc::new(Gate::default());
        let server = Server::start(
            settings(),
            Hooks {
                after_commit: Some(gate.clone()),
                ..Hooks::default()
            },
        );
        server.ready().await;
        let addr = server.addr;
        let author = register(addr, "ari").await;
        let input = json!({"author":author,"body":"half-closed"}).to_string();
        let mut socket = raw_socket(
            addr,
            &format!(
                "POST /api/createPost HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{input}",
                input.len()
            ),
        );
        entered(&gate).await;
        let result = spawn_blocking(move || {
            socket.get_mut().shutdown(std::net::Shutdown::Write)?;
            socket.read(&mut [0])
        })
        .await
        .unwrap();
        gate.release();
        assert_eq!(result.unwrap(), 0);
        assert_eq!(post(addr, "postCount", json!({})).await.body, 1);
        server.finish().unwrap();
    });
}

#[test]
fn rejected_uploads_deliver_the_error_and_close() {
    run(async {
        let server = Server::start(settings(), Hooks::default());
        server.ready().await;
        let addr = server.addr;
        for (request, status, code) in [
            (
                "POST /api/echo HTTP/1.1\r\nOrigin: https://evil.example",
                403,
                "Forbidden",
            ),
            (
                "POST /api/echo HTTP/1.1\r\nContent-Type: text/plain",
                415,
                "UnsupportedMediaType",
            ),
            ("POST /api/unknown HTTP/1.1", 404, "NotFound"),
            ("PUT /api/echo HTTP/1.1", 405, "MethodNotAllowed"),
        ] {
            spawn_blocking(move || {
                let mut socket = raw_socket(
                    addr,
                    &format!("{request}\r\nHost: localhost\r\nContent-Length: 100000\r\n\r\n{{"),
                );
                let head = response_head(&mut socket);
                assert!(head.starts_with(&format!("HTTP/1.1 {status}")), "{head}");
                assert!(head.contains("connection: close"), "{head}");
                if status == 405 {
                    assert!(head.contains("allow: POST"), "{head}");
                }
                let mut body = String::new();
                socket.read_to_string(&mut body).unwrap();
                assert_eq!(
                    serde_json::from_str::<serde_json::Value>(&body).unwrap(),
                    json!({"error":code})
                );
            })
            .await
            .unwrap();
        }
        server.finish().unwrap();
    });
}

#[test]
fn the_panic_hook_reports_an_unrouted_thread() {
    use std::{
        process::{Command, Stdio},
        sync::mpsc,
        thread,
    };

    const CHILD: &str = "TRANSPORT_HTTP_UNROUTED_PANIC_TEST";
    if std::env::var_os(CHILD).is_some() {
        transport_http::install_panic_hook();
        assert!(
            thread::spawn(|| panic!("unrouted diagnostic"))
                .join()
                .is_err()
        );
        let mut release = String::new();
        std::io::stdin().read_line(&mut release).unwrap();
        return;
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "lifecycle::the_panic_hook_reports_an_unrouted_thread",
        ])
        .env(CHILD, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (sent, received) = mpsc::channel();
    let stderr = child.stderr.take().unwrap();
    let reader = thread::spawn(move || {
        let mut line = String::new();
        BufReader::new(stderr).read_line(&mut line).unwrap();
        let _ = sent.send(line);
    });
    let line = received.recv_timeout(WAIT);
    if line.is_err() {
        let _ = child.kill();
    }
    drop(child.stdin.take());
    let status = child.wait().unwrap();
    reader.join().unwrap();
    let line = line.unwrap();
    assert!(status.success());
    assert!(line.starts_with("panic at "), "{line}");
    assert!(line.contains("lifecycle.rs"), "{line}");
    assert!(line.contains("unrouted diagnostic"), "{line}");
}
