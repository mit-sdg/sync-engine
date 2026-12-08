use std::{
    collections::BTreeMap,
    sync::{Barrier, LazyLock, mpsc},
};

use engine::{
    Code, CommitMode, CommitSequences, Fault, Reply, Request as Route, Served, Store, TraceId,
    application::AfterOutcome,
    persistence::{Journal, MemoryJournal, Replay},
    wire::{Shape, Value as Wire, json as wire_json, object_from},
};
use forum::{Computing, generated::App};
use transport_http::{Contract, Settings, serve};

use super::*;

struct Forum(App);

fn route(path: &str) -> &'static Route<App> {
    App::requests()
        .iter()
        .find(|request| request.address == path)
        .unwrap()
}

fn start(journal: MemoryJournal, now: u64, verifier: Option<&str>) -> App {
    let verifier = verifier.map(|text| {
        use engine::wire::Wire as _;
        forum::authenticating::values::PasswordVerifier::decode(
            &Wire::String(text.into()),
            &engine::wire::WireCx::default(),
        )
        .unwrap()
    });
    forum::start_with_journal(
        Computing::new("http://localhost:8080".into(), verifier),
        now,
        0,
        |bytes| {
            bytes.fill(3);
            Ok(())
        },
        Some(Box::new(journal)),
    )
    .unwrap()
}

fn fields(input: &Wire) -> (&str, &Wire) {
    let Wire::String(path) = input.required_field("path").unwrap() else {
        panic!("expected a request path")
    };
    (path, input.required_field("input").unwrap())
}

impl Served for Forum {
    fn requests() -> &'static [Route<Self>] {
        static REQUESTS: LazyLock<[Route<Forum>; 2]> = LazyLock::new(|| {
            [
                Route::write(
                    "write",
                    "/write",
                    &[],
                    Shape::Any,
                    Shape::Any,
                    |app, now, seed, input| {
                        let (path, input) = fields(input);
                        let route = route(path);
                        assert!(route.writes);
                        route.run(&mut app.0, now, seed, input)
                    },
                ),
                Route::read(
                    "read",
                    "/read",
                    &[],
                    Shape::Any,
                    Shape::Any,
                    |app, now, seed, input| {
                        let (path, input) = fields(input);
                        let watermark = app.sequences().committed;
                        let answer = (route(path).reader().unwrap())(&app.0, now, seed, input);
                        match answer {
                            Reply::Answered(answer) => Reply::Answered(object_from([
                                ("watermark", Wire::Integer(watermark.into())),
                                ("now", Wire::Integer(now.into())),
                                ("seed", Wire::Integer(seed.into())),
                                ("answer", answer),
                            ])),
                            other => other,
                        }
                    },
                ),
            ]
        });
        &*REQUESTS
    }

    fn sequences(&self) -> CommitSequences {
        self.0.sequences()
    }
    fn committed_now(&self) -> u64 {
        self.0.committed_now()
    }
    fn sync(&self) -> Result<u64, Fault> {
        self.0.sync()
    }
    fn set_commit_mode(&mut self, mode: CommitMode) {
        self.0.set_commit_mode(mode);
    }
    fn has_pending_after(&self) -> bool {
        self.0.has_pending_after()
    }
    fn run_after_with(
        &mut self,
        next: impl FnMut(&mut Store) -> Option<(u64, u64)>,
    ) -> Vec<AfterOutcome> {
        Served::run_after_with(&mut self.0, next)
    }
    fn stopped(&self) -> Option<&Fault> {
        self.0.stopped()
    }
    fn trace(&self, id: TraceId) -> Option<Fault> {
        self.0.trace(id)
    }
}

fn at_watermark(replay: &Replay, watermark: u64) -> App {
    assert!(replay.snapshot.is_none());
    let mut prefix = MemoryJournal::default();
    for (sequence, commit) in (1..=watermark).zip(&replay.changes) {
        prefix
            .append(sequence, &replay.schema, commit, None)
            .unwrap();
    }
    assert_eq!(prefix.sync().unwrap(), watermark);
    start(prefix, 0, None)
}

fn wire(value: &Value) -> Wire {
    wire_json::decode(value.to_string().as_bytes(), 65_536).unwrap()
}

fn request(client: &Client, path: &str, input: &Value) -> Value {
    client
        .post(
            if matches!(path, "/threads/get" | "/reactions/forTarget") {
                "/api/read"
            } else {
                "/api/write"
            },
            None,
            json!({ "path": path, "input": input }),
        )
        .json
}

struct Read {
    path: &'static str,
    input: Value,
    record: Value,
}

#[test]
fn concurrent_forum_reads_equal_journal_replay_and_both_queues_make_progress() {
    let (listening, addr) = mpsc::channel();
    let (stop, shutdown) = tokio::sync::oneshot::channel();
    let journal = MemoryJournal::default();
    let server_journal = journal.clone();
    let verifier = setup_verifier();
    let server = thread::spawn(move || {
        serve(
            move |now, _, _| Ok(Forum(start(server_journal, now, Some(&verifier)))),
            Contract::new("/api"),
            Settings {
                bind: ([127, 0, 0, 1], 0).into(),
                reader_threads: 3,
                seed: Box::new(|| Ok(19)),
                on_listening: Box::new(move |bound, _| listening.send(bound).unwrap()),
                ..Settings::default()
            },
            async {
                let _ = shutdown.await;
            },
        )
        .unwrap();
    });
    let addr = addr.recv_timeout(TEST_DEADLINE).unwrap();
    let client = Client::new(addr);
    let deadline = Instant::now() + TEST_DEADLINE;
    while client.send("/health/ready", None, None).unwrap().status != 200 {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    request(
        &client,
        "/setup/register-admin",
        &json!({
            "setupSecret": SETUP_SECRET, "username": USERNAME, "password": PASSWORD,
            "displayName": "Alice", "email": "alice@example.test"
        }),
    );
    let session = request(&client, "/auth/login", &credentials())["session"].clone();
    let anchor = request(
        &client,
        "/threads/create",
        &json!({ "session": session, "content": "Anchor" }),
    );
    let mut reads = Vec::new();
    for (readers, writers) in [(8, 1), (1, 8)] {
        let start = Barrier::new(readers + writers);
        let (phase_reads, mut read_latency, mut write_latency) = thread::scope(|scope| {
            let (start, session, anchor) = (&start, &session, &anchor);
            let reader_jobs: Vec<_> = (0..readers)
                .map(|_| {
                    scope.spawn(move || {
                        let client = Client::new(addr);
                        start.wait();
                        (0..20)
                            .map(|index| {
                                let (path, input) = if index % 2 == 0 {
                                    (
                                        "/threads/get",
                                        json!({ "conversation": anchor["conversation"], }),
                                    )
                                } else {
                                    ("/reactions/forTarget", json!({ "target": anchor["post"] }))
                                };
                                let started = Instant::now();
                                let record = request(&client, path, &input);
                                (
                                    Read {
                                        path,
                                        input,
                                        record,
                                    },
                                    started.elapsed(),
                                )
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            let writer_jobs: Vec<_> = (0..writers).map(|writer| scope.spawn(move || {
                let client = Client::new(addr);
                start.wait();
                (0..20).map(|index| {
                    let started = Instant::now();
                    request(&client, "/threads/reply", &json!({
                        "session": session, "parent": anchor["node"], "content": format!("Reply {writers}-{writer}-{index}")
                    }));
                    started.elapsed()
                }).collect::<Vec<_>>()
            })).collect();
            let (reads, read_latency): (Vec<_>, Vec<_>) = reader_jobs
                .into_iter()
                .flat_map(|job| job.join().unwrap())
                .unzip();
            let write_latency: Vec<_> = writer_jobs
                .into_iter()
                .flat_map(|job| job.join().unwrap())
                .collect();
            (reads, read_latency, write_latency)
        });
        for latencies in [&mut read_latency, &mut write_latency] {
            latencies.sort_unstable();
            let p99 = latencies[(latencies.len() * 99).div_ceil(100) - 1];
            assert!(
                p99 < Duration::from_secs(2),
                "{readers} readers, {writers} writers, p99 {p99:?}"
            );
        }
        reads.extend(phase_reads);
    }
    stop.send(()).unwrap();
    server.join().unwrap();
    let replay = journal.replay().unwrap();
    let mut states = BTreeMap::new();
    for read in reads {
        let watermark = read.record["watermark"].as_u64().unwrap();
        let now = read.record["now"].as_u64().unwrap();
        let seed = read.record["seed"].as_u64().unwrap();
        let app = states
            .entry(watermark)
            .or_insert_with(|| at_watermark(&replay, watermark));
        assert_eq!(app.sequences().committed, watermark);
        assert!(now >= app.committed_now());
        let answer: Reply<Wire, Code> =
            (route(read.path).reader().unwrap())(app, now, seed, &wire(&read.input));
        let Reply::Answered(answer) = answer else {
            panic!("{answer:?}")
        };
        let answer: Value = serde_json::from_slice(&wire_json::encode(&answer).unwrap()).unwrap();
        assert_eq!(
            answer, read.record["answer"],
            "{} at {watermark}",
            read.path
        );
    }
    assert!(states.len() > 2);
}
