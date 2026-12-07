use std::{
    io::Write,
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
        assert_eq!(get(server.addr, "/health/live").await.status, 200);
        get(server.addr, "/health/ready")
            .await
            .error(503, "Unavailable");
        post(server.addr, "register", json!({"name": "too early"}))
            .await
            .error(503, "Unavailable");
        startup.release();
        server.ready().await;
        server.finish().unwrap();
    });
}

#[test]
fn startup_fault_is_returned_to_serve() {
    run(async {
        let server = Server::launch(
            settings(),
            transport_http::Contract::new("/api"),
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
        let inputs = post(addr, "flowInputs", json!({})).await;
        assert_eq!(
            inputs.body,
            json!({"now":130,"seed":8,"after":[[110,4],[120,5],[120,6],[130,7]]})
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
        let unsafe_reply = post(addr, "unsafeInteger", json!({})).await;
        assert_eq!(unsafe_reply.status, 500);
        assert_eq!(unsafe_reply.body["error"], "InternalError");
        assert!(
            unsafe_reply.body["trace"]
                .as_str()
                .unwrap()
                .starts_with("http-")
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
        let created = post(addr, "createPost", json!({"author":author,"body":"first"})).await;
        assert_eq!(created.status, 200, "reply must be delivered before after");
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
        gate.release();
        assert_eq!(first(&mut clients).await.status, 200);
        server.finish().unwrap();
        assert_eq!(seeds.load(Ordering::Relaxed), 12); // Startup, register, and two posts with four after runs each.
    });
}

#[test]
fn only_a_still_queued_request_can_time_out() {
    run(async {
        let gate = Arc::new(Gate::default());
        let server = Server::start(
            Settings {
                queue_timeout: Duration::from_millis(100),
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
        let claimed = post_task(
            addr,
            "createPost",
            json!({"author":author,"body":"claimed"}),
        );
        entered(&gate).await;
        post(
            addr,
            "createPost",
            json!({"author":author,"body":"must not run"}),
        )
        .await
        .error(503, "Unavailable");
        assert!(!claimed.is_finished());
        gate.release();
        assert_eq!(claimed.await.unwrap().status, 200);
        assert_eq!(post(addr, "postCount", json!({})).await.body, 1);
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
fn writer_death_answers_waiters_and_later_requests_and_removes_readiness() {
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
        for fault in [
            dying.await.unwrap(),
            first(&mut clients).await,
            post(addr, "register", json!({"name":"later"})).await,
        ] {
            assert_eq!(fault.status, 500);
            assert_eq!(fault.body["error"], "InternalError");
            assert!(fault.body["trace"].is_string());
        }
        get(addr, "/health/ready").await.error(503, "Unavailable");
        assert_eq!(get(addr, "/health/live").await.status, 200);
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
        io::{BufRead, BufReader},
        process::{Command, Stdio},
    };
    use transport_http::serve;

    const CHILD: &str = "TRANSPORT_HTTP_SIGNAL_TEST";
    if std::env::var_os(CHILD).is_some() {
        let settings = Settings {
            bind: ([127, 0, 0, 1], 0).into(),
            on_listening: Box::new(|addr, _| println!("listening {addr}")),
            ..settings()
        };
        let result = serve(
            |now, seed, entropy| Fixture::start(Hooks::default(), now, seed, entropy),
            contract(),
            settings,
            pending(),
        );
        assert!(matches!(result, Err(ServeError::WriterStopped)));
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
        let fault = post(addr, "register", json!({"name":"blocked"})).await;
        assert_eq!(fault.status, 500);
        let trace = fault.body["trace"].as_str().unwrap().to_owned();
        let panic = post(addr, "panic", json!({})).await;
        assert_eq!(panic.status, 500);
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
        for secret in ["cookie-secret", "query-secret", "body-secret"] {
            assert!(!stderr.contains(secret), "{stderr}");
        }
        assert!(
            stderr
                .lines()
                .any(|line| line == "application writer stopped"),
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
            lines[1].contains(&format!("trace={trace} now=")) && lines[1].contains(" seed="),
            "{stderr}"
        );
    });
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
