use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::{LazyLock, mpsc},
    time::Duration,
};

use engine::{
    CommitSequences, Failure, Key, Relations, Single, Store, TraceId,
    application::{AfterQueue, Traces},
    persistence::{
        AfterPayload, Block, BlockKind, ChangeSet, Journal, JournalError, LoadError, LoadedState,
        MemoryJournal, SchemaDescription, Snapshot,
    },
    wire::{Shape, WireCx, after_envelope},
};

use super::*;
use crate::{Contract, Settings, serve, tests::WAIT};

struct PausedJournal {
    memory: MemoryJournal,
    appended: u64,
    syncing: mpsc::Sender<u64>,
    complete: mpsc::Receiver<bool>,
    reject_after: bool,
}

impl Journal for PausedJournal {
    fn store_id(&self) -> Result<[u8; 16], JournalError> {
        self.memory.store_id()
    }

    fn load_state(&mut self) -> Result<Option<LoadedState>, LoadError> {
        self.memory.load_state()
    }

    fn append(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: Option<&Snapshot>,
    ) -> Result<(), JournalError> {
        if self.reject_after && commit.request == "deferred" {
            return Err(JournalError::Encoding);
        }
        self.memory.append(sequence, schema, commit, checkpoint)?;
        self.appended = sequence;
        Ok(())
    }

    fn sync(&mut self) -> Result<u64, JournalError> {
        if self.appended == 1 {
            return self.memory.sync();
        }
        self.syncing.send(self.appended).unwrap();
        if self.complete.recv_timeout(WAIT).unwrap() {
            self.memory.sync()
        } else {
            Err(JournalError::Unavailable)
        }
    }

    fn checkpoint(&mut self, snapshot: &Snapshot) -> Result<(), JournalError> {
        self.syncing.send(self.appended).unwrap();
        assert!(self.complete.recv_timeout(WAIT).unwrap());
        self.memory.checkpoint(snapshot)
    }
}

struct App {
    store: Store,
    row: Single<Value>,
    after: AfterQueue<Value>,
    wire: WireCx,
    traces: Traces,
    observed: mpsc::Sender<bool>,
}

impl App {
    fn start(journal: PausedJournal, observed: mpsc::Sender<bool>) -> Self {
        let mut store = Store::new().unwrap();
        const ROW: Key = Key::new("Row");
        let relations = Relations::new(&mut store, &[ROW]);
        let row = Single::<Value>::new(&mut store, relations, ROW, |_, _| {});
        row.persist(&mut store, "Example.Row");
        let after = AfterQueue::<Value>::new(&mut store).unwrap();
        let mut wire = WireCx::default();
        after.persist(&mut store, &mut wire).unwrap();
        let mut schema = SchemaDescription {
            blocks: vec![Block {
                name: "Example.Row".into(),
                kind: BlockKind::Singleton { required: false },
                row: Default::default(),
            }],
            ..Default::default()
        };
        AfterQueue::<Value>::describe(
            &mut schema,
            vec![AfterPayload {
                reaction: "deferred".into(),
                version: 1,
                fields: vec![],
            }],
        );
        let mut store = store
            .open_journal(Box::new(journal), &wire, schema, &[])
            .unwrap();
        store.startup(0, 0, |_| Ok::<_, Code>(())).unwrap();
        Self {
            store,
            row,
            after,
            wire,
            traces: Traces::default(),
            observed,
        }
    }
}

impl Served for App {
    fn store_id(&self) -> Option<[u8; 16]> {
        self.store.store_id()
    }

    fn requests() -> &'static [Request<Self>] {
        static REQUESTS: LazyLock<[Request<App>; 7]> = LazyLock::new(|| {
            [
                Request::write(
                    "put",
                    "/put",
                    &[],
                    Shape::Row(vec![]),
                    Shape::Null,
                    |app: &mut App, now, seed, _| {
                        app.store
                            .flow(now, seed, |flow| {
                                app.row.tx(flow).set(Value::Bool(true));
                                Ok::<_, Code>(())
                            })
                            .unwrap();
                        Reply::Answered(Value::Null)
                    },
                ),
                Request::write(
                    "delete",
                    "/delete",
                    &[],
                    Shape::Row(vec![]),
                    Shape::Null,
                    |app: &mut App, now, seed, _| {
                        app.store
                            .flow(now, seed, |flow| {
                                app.row.tx(flow).clear();
                                Ok::<_, Code>(())
                            })
                            .unwrap();
                        Reply::Answered(Value::Null)
                    },
                ),
                Request::read(
                    "get",
                    "/get",
                    &[],
                    Shape::Row(vec![]),
                    Shape::Boolean,
                    |app: &App, now, _| {
                        let present = app
                            .store
                            .read(now, |flow| Ok::<_, Code>(app.row.get(flow).is_some()))
                            .unwrap();
                        app.observed.send(present).unwrap();
                        Reply::Answered(Value::Bool(present))
                    },
                ),
                Request::read(
                    "panic",
                    "/panic",
                    &[],
                    Shape::Null,
                    Shape::Null,
                    |_, _, _| panic!("reader panicked"),
                ),
                Request::read(
                    "reenter",
                    "/reenter",
                    &[],
                    Shape::Null,
                    Shape::Null,
                    |_, _, _| {
                        let handle = WriterHandle::<App>(Arc::new(Handles(Arc::new(Queue {
                            senders: Mutex::new(None),
                            started: AtomicBool::new(false),
                            has_journal: AtomicBool::new(false),
                            release: Release::default(),
                            sources: Mutex::new(Sources::new(Box::new(|| 0), Box::new(|| Ok(0)))),
                        }))));
                        assert_eq!(handle.run(|_, _, _| ()), Err(RunError::Reentrant));
                        assert_eq!(handle.run_shared(|_, _, _| ()), Err(RunError::Reentrant));
                        Reply::Answered(Value::Null)
                    },
                ),
                Request::write(
                    "once",
                    "/once",
                    &["AlreadySet"],
                    Shape::Row(vec![]),
                    Shape::Null,
                    |app: &mut App, now, seed, _| {
                        let result = app.store.flow(now, seed, |flow| {
                            if app.row.get(flow).is_some() {
                                return Err("AlreadySet");
                            }
                            app.row.tx(flow).set(Value::Bool(true));
                            Ok(())
                        });
                        assert_eq!(result, Err(Failure::Refused("AlreadySet")));
                        Reply::Failed("AlreadySet")
                    },
                ),
                Request::write(
                    "defer",
                    "/defer",
                    &["Deferred"],
                    Shape::Boolean,
                    Shape::Null,
                    |app: &mut App, now, seed, input| {
                        app.store
                            .flow(now, seed, |flow| {
                                assert!(app.after.enqueue(flow, after_envelope("deferred", 1, [])));
                                Ok::<_, Code>(())
                            })
                            .unwrap();
                        if *input == Value::Bool(true) {
                            Reply::CommittedError("Deferred")
                        } else {
                            Reply::Answered(Value::Null)
                        }
                    },
                )
                .with_committed_errors(&["Deferred"]),
            ]
        });
        &*REQUESTS
    }

    fn has_pending_after(&self) -> bool {
        self.after.has_pending(&self.store)
    }

    fn run_after_with(
        &mut self,
        next: impl FnMut(&mut Store) -> Option<(u64, u64)>,
    ) -> Vec<AfterOutcome> {
        self.after.drain_with(
            &mut self.store,
            &self.traces,
            next,
            &self.wire,
            |_| "deferred",
            |flow, _| {
                if self.row.get(flow).is_none() {
                    self.row.tx(flow).set(Value::Bool(true));
                    assert!(self.after.enqueue(flow, after_envelope("deferred", 1, [])));
                }
                Ok(())
            },
        )
    }

    fn sequences(&self) -> CommitSequences {
        self.store.sequences()
    }

    fn set_commit_mode(&mut self, mode: CommitMode) {
        self.store.set_commit_mode(mode);
    }

    fn sync(&self) -> Result<u64, Fault> {
        self.store.sync()
    }

    fn stopped(&self) -> Option<&Fault> {
        self.store.stopped()
    }

    fn trace(&self, _: TraceId) -> Option<Fault> {
        None
    }
}

struct Server {
    addr: SocketAddr,
    writer: WriterHandle<App>,
    stop: Option<oneshot::Sender<()>>,
    done: mpsc::Receiver<Result<(), ServeError>>,
    syncing: mpsc::Receiver<u64>,
    observed: mpsc::Receiver<bool>,
    complete: mpsc::Sender<bool>,
}

impl Server {
    fn start() -> Self {
        Self::start_with(|_| {})
    }

    fn start_with(configure: impl FnOnce(&mut Settings<App>) + Send + 'static) -> Self {
        Self::start_server(false, configure)
    }

    fn start_server(
        reject_after: bool,
        configure: impl FnOnce(&mut Settings<App>) + Send + 'static,
    ) -> Self {
        let (listening, bound) = mpsc::channel();
        let (stop, shutdown) = oneshot::channel();
        let (observed, observations) = mpsc::channel();
        let (syncing, sync_event) = mpsc::channel();
        let (complete, flush) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        thread::spawn(move || {
            let mut settings = Settings {
                bind: ([127, 0, 0, 1], 0).into(),
                queue_size: 128,
                reader_threads: 2,
                commit_batch_age: Duration::from_secs(30),
                on_listening: Box::new(move |addr, writer| listening.send((addr, writer)).unwrap()),
                ..Settings::default()
            };
            configure(&mut settings);
            let result = serve(
                move |_, _, _| {
                    Ok(App::start(
                        PausedJournal {
                            memory: MemoryJournal::new().unwrap(),
                            appended: 0,
                            syncing,
                            complete: flush,
                            reject_after,
                        },
                        observed,
                    ))
                },
                Contract::new("/api").expose(App::requests().iter().map(|request| request.address)),
                settings,
                async {
                    let _ = shutdown.await;
                },
            );
            finished.send(result).unwrap();
        });
        let (addr, writer) = bound.recv_timeout(WAIT).unwrap();
        let deadline = Instant::now() + WAIT;
        while !writer.started() {
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
        Self {
            addr,
            writer,
            stop: Some(stop),
            done,
            syncing: sync_event,
            observed: observations,
            complete,
        }
    }

    fn shutdown(&mut self) {
        self.stop.take().unwrap().send(()).unwrap();
        let deadline = Instant::now() + WAIT;
        while self.writer.available().is_ok() {
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
    }

    fn hold_writer(&self) -> mpsc::Sender<()> {
        let (go, wait) = mpsc::channel();
        self.writer
            .0
            .submit(
                Work::Local(Box::new(move |_, _, _| {
                    wait.recv_timeout(WAIT).unwrap();
                    Box::new(|| {})
                })),
                |senders| &senders.writes,
            )
            .unwrap();
        go
    }

    fn submit(&self, name: &str) -> oneshot::Receiver<Option<Finished>> {
        self.submit_input(name, Value::Null)
    }

    fn submit_input(&self, name: &str, input: Value) -> oneshot::Receiver<Option<Finished>> {
        let request = App::requests()
            .iter()
            .find(|request| request.name == name)
            .unwrap();
        let (reply, receive) = oneshot::channel();
        let work = RequestWork {
            key: None,
            request,
            input,
            reply,
            delivery: Delivery::Http(Instant::now() + WAIT),
            progress: Arc::new(Progress::default()),
        };
        if request.reader().is_some() {
            self.writer
                .0
                .submit(work, |senders| &senders.reads)
                .unwrap();
        } else {
            self.writer
                .0
                .submit(Work::Request(work), |senders| &senders.writes)
                .unwrap();
        }
        receive
    }
}

#[test]
fn writes_and_observing_reads_and_refusals_wait_for_sync_even_during_shutdown() {
    for success in [true, false] {
        let mut server = Server::start();
        let durable_read = server.submit("get");
        assert_eq!(server.observed.recv_timeout(WAIT), Ok(false));
        assert_eq!(
            durable_read.blocking_recv().unwrap().unwrap().reply,
            RequestReply::Fresh(Reply::Answered(Value::Bool(false)))
        );
        let go = server.hold_writer();
        let mut pending = [
            (server.submit("put"), Reply::Answered(Value::Null)),
            (server.submit("once"), Reply::Failed("AlreadySet")),
            (server.submit("put"), Reply::Answered(Value::Null)),
        ];
        go.send(()).unwrap();
        assert_eq!(server.syncing.recv_timeout(WAIT).unwrap(), 3);
        let mut queued = server.submit("get");
        assert_eq!(server.observed.recv_timeout(WAIT), Ok(true));
        for receive in pending
            .iter_mut()
            .map(|(receive, _)| receive)
            .chain([&mut queued])
        {
            assert!(matches!(
                receive.try_recv(),
                Err(oneshot::error::TryRecvError::Empty)
            ));
        }
        server.shutdown();
        server.complete.send(success).unwrap();
        for (receive, reply) in pending
            .into_iter()
            .chain([(queued, Reply::Answered(Value::Bool(true)))])
        {
            if success {
                assert_eq!(
                    receive.blocking_recv().unwrap().unwrap().reply,
                    RequestReply::Fresh(reply)
                );
            } else {
                assert!(receive.blocking_recv().is_err());
            }
        }
        let result = server.done.recv_timeout(WAIT).unwrap();
        if success {
            result.unwrap();
        } else {
            assert!(matches!(result, Err(ServeError::WriterStopped)));
        }
    }
}

#[test]
fn a_read_that_observes_an_unsynced_deletion_waits_for_durability() {
    for success in [true, false] {
        let mut server = Server::start();
        let put = server.submit("put");
        assert_eq!(server.syncing.recv_timeout(WAIT), Ok(2));
        server.complete.send(true).unwrap();
        assert!(put.blocking_recv().unwrap().is_some());

        let delete = server.submit("delete");
        assert_eq!(server.syncing.recv_timeout(WAIT), Ok(3));
        let mut read = server.submit("get");
        assert_eq!(server.observed.recv_timeout(WAIT), Ok(false));
        assert!(matches!(
            read.try_recv(),
            Err(oneshot::error::TryRecvError::Empty)
        ));

        server.complete.send(success).unwrap();
        if success {
            assert!(delete.blocking_recv().unwrap().is_some());
            assert_eq!(
                read.blocking_recv().unwrap().unwrap().reply,
                RequestReply::Fresh(Reply::Answered(Value::Bool(false)))
            );
            server.shutdown();
            server.done.recv_timeout(WAIT).unwrap().unwrap();
        } else {
            assert!(delete.blocking_recv().is_err());
            assert!(read.blocking_recv().is_err());
            assert!(matches!(
                server.done.recv_timeout(WAIT).unwrap(),
                Err(ServeError::WriterStopped)
            ));
        }
    }
}

#[test]
fn readers_release_durable_answers_while_a_checkpoint_waits_for_disk() {
    let mut server = Server::start();
    thread::scope(|scope| {
        let writer = server.writer.clone();
        let snapshot = scope.spawn(move || writer.run_shared(|app, _, _| app.store.checkpoint()));
        assert_eq!(server.syncing.recv_timeout(WAIT).unwrap(), 1);
        let read = server.submit("get");
        let received = crate::tests::runtime().block_on(async { time::timeout(WAIT, read).await });
        server.complete.send(true).unwrap();
        assert_eq!(
            received.unwrap().unwrap().unwrap().reply,
            RequestReply::Fresh(Reply::Answered(Value::Bool(false)))
        );
        snapshot.join().unwrap().unwrap().unwrap();
    });
    server.shutdown();
    server.done.recv_timeout(WAIT).unwrap().unwrap();
}

fn post(server: &Server, route: &str, body: &str) -> TcpStream {
    let mut conn = TcpStream::connect(server.addr).unwrap();
    conn.set_read_timeout(Some(WAIT)).unwrap();
    write!(conn, "POST /api/{route} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    conn
}

fn read_http(mut conn: TcpStream) -> String {
    let mut response = String::new();
    conn.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn a_failed_sync_closes_the_connection_for_an_unsynced_write() {
    let server = Server::start();
    let conn = post(&server, "put", "{}");
    assert_eq!(server.syncing.recv_timeout(WAIT), Ok(2));
    server.complete.send(false).unwrap();
    assert_eq!(
        read_http(conn),
        "",
        "unsynced write received an HTTP answer"
    );
    assert!(matches!(
        server.done.recv_timeout(WAIT).unwrap(),
        Err(ServeError::WriterStopped)
    ));
}

#[test]
fn a_failed_sync_returns_an_uncommitted_500_for_a_waiting_read() {
    let server = Server::start();
    let put = server.submit("put");
    assert_eq!(server.syncing.recv_timeout(WAIT), Ok(2));
    let read = post(&server, "get", "{}");
    assert_eq!(server.observed.recv_timeout(WAIT), Ok(true));
    server.complete.send(false).unwrap();
    let response = read_http(read);
    assert!(response.starts_with("HTTP/1.1 500 "), "{response}");
    assert!(response.contains("InternalError"), "{response}");
    assert!(!response.contains("committed"), "{response}");
    assert!(put.blocking_recv().is_err());
    assert!(matches!(
        server.done.recv_timeout(WAIT).unwrap(),
        Err(ServeError::WriterStopped)
    ));
}

#[test]
fn a_durable_parent_gets_a_committed_500_when_its_after_run_cannot_progress() {
    let server = Server::start_server(true, |settings| settings.commit_batch_writes = 1);
    let conn = post(&server, "defer", "false");
    assert_eq!(server.syncing.recv_timeout(WAIT), Ok(2));
    server.complete.send(true).unwrap();
    let response = read_http(conn);
    assert!(response.starts_with("HTTP/1.1 500 "), "{response}");
    assert!(response.contains("InternalError"), "{response}");
    assert!(response.contains("\"committed\":true"), "{response}");
    assert!(matches!(
        server.done.recv_timeout(WAIT).unwrap(),
        Err(ServeError::AfterBlocked { .. })
    ));
}

#[test]
fn a_backlog_syncs_at_64_writes_then_flushes_the_remainder() {
    let mut server = Server::start();
    let go = server.hold_writer();
    let answers: Vec<_> = (0..65).map(|_| server.submit("put")).collect();
    go.send(()).unwrap();
    for sequence in [65, 66] {
        assert_eq!(server.syncing.recv_timeout(WAIT).unwrap(), sequence);
        server.complete.send(true).unwrap();
    }
    for answer in answers {
        assert_eq!(
            answer.blocking_recv().unwrap().unwrap().reply,
            RequestReply::Fresh(Reply::Answered(Value::Null))
        );
    }
    server.shutdown();
    server.done.recv_timeout(WAIT).unwrap().unwrap();
}

#[test]
fn shutdown_syncs_after_runs_together_before_exiting() {
    let mut server = Server::start();
    let mut answer = server.submit("defer");
    assert_eq!(server.syncing.recv_timeout(WAIT).unwrap(), 4);
    server.shutdown();
    assert!(matches!(
        answer.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    assert!(matches!(
        server.done.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
    server.complete.send(true).unwrap();
    assert_eq!(
        answer.blocking_recv().unwrap().unwrap().reply,
        RequestReply::Fresh(Reply::Answered(Value::Null))
    );
    server.done.recv_timeout(WAIT).unwrap().unwrap();
}

#[test]
fn failed_release_never_advances() {
    let release = Release::default();
    let (first, pending) = oneshot::channel();
    release.register(
        1,
        Box::new(move || {
            let _ = first.send(());
        }),
    );
    release.fail();
    release.advance(1, &[]);
    let (second, later) = oneshot::channel();
    release.register(
        1,
        Box::new(move || {
            let _ = second.send(());
        }),
    );
    assert!(pending.blocking_recv().is_err());
    assert!(later.blocking_recv().is_err());
}

#[test]
fn callback_sync_advances_release_for_the_callback_and_reads() {
    let mut server = Server::start();
    thread::scope(|scope| {
        let writer = server.writer.clone();
        let caller = scope.spawn(move || {
            writer.run(|app, now, seed| {
                app.store
                    .flow(now, seed, |flow| {
                        app.row.tx(flow).set(Value::Bool(true));
                        Ok::<_, Code>(())
                    })
                    .unwrap();
                app.store.sync().unwrap()
            })
        });
        assert_eq!(server.syncing.recv_timeout(WAIT), Ok(2));
        let read = server.submit("get");
        server.complete.send(true).unwrap();
        assert_eq!(server.observed.recv_timeout(WAIT), Ok(true));
        let barrier = server.hold_writer();
        barrier.send(()).unwrap();
        server.shutdown();
        server.done.recv_timeout(WAIT).unwrap().unwrap();
        assert_eq!(caller.join().unwrap(), Ok(2));
        assert_eq!(
            read.blocking_recv().unwrap().unwrap().reply,
            RequestReply::Fresh(Reply::Answered(Value::Bool(true)))
        );
    });
}

#[test]
fn shutdown_fails_if_an_after_run_cannot_record_its_failure() {
    let server = Server::start_server(true, |_| {});
    server.complete.send(true).unwrap();
    let parent = server.submit("defer");
    assert!(
        parent.blocking_recv().is_err(),
        "parent escaped an undrainable after run"
    );
    assert!(matches!(
        server.done.recv_timeout(WAIT).unwrap(),
        Err(ServeError::AfterBlocked { .. })
    ));
}

#[test]
fn reads_use_the_clock_without_calling_the_seed_source() {
    let mut server = Server::start_with(|settings| {
        let mut seeds = 0;
        settings.seed = Box::new(move || {
            seeds += 1;
            if seeds == 1 {
                Ok(123)
            } else {
                Err(io::Error::other("seed unavailable"))
            }
        });
    });
    let read = server.submit("get");
    assert_eq!(
        read.blocking_recv().unwrap().unwrap().reply,
        RequestReply::Fresh(Reply::Answered(Value::Bool(false)))
    );
    server.shutdown();
    server.done.recv_timeout(WAIT).unwrap().unwrap();
}

#[test]
fn reader_panic_fails_pending_answers_and_stops_the_server() {
    let server = Server::start();
    let put = server.submit("put");
    assert_eq!(server.syncing.recv_timeout(WAIT), Ok(2));
    let read = server.submit("panic");
    assert!(read.blocking_recv().is_err());
    let deadline = Instant::now() + WAIT;
    while server.writer.available().is_ok() && Instant::now() < deadline {
        thread::yield_now();
    }
    server.complete.send(true).unwrap();
    assert!(
        put.blocking_recv().is_err(),
        "a waiting answer escaped after the reader panicked"
    );
    assert!(matches!(
        server.done.recv_timeout(WAIT).unwrap(),
        Err(ServeError::WriterStopped)
    ));
}

#[test]
fn a_reader_cannot_wait_on_writer_handles() {
    let mut server = Server::start();
    let reply = server.submit("reenter").blocking_recv().unwrap().unwrap();
    assert_eq!(
        reply.reply,
        RequestReply::Fresh(Reply::Answered(Value::Null))
    );
    server.shutdown();
    server.done.recv_timeout(WAIT).unwrap().unwrap();
}

#[test]
fn a_reader_error_fails_pending_answers_and_stops_the_server() {
    let server = Server::start();
    let put = server.submit("put");
    assert_eq!(server.syncing.recv_timeout(WAIT), Ok(2));
    let (reply, receive) = oneshot::channel();
    server
        .writer
        .0
        .submit(
            RequestWork {
                key: None,
                request: &App::requests()[0],
                input: Value::Null,
                reply,
                delivery: Delivery::Http(Instant::now() + WAIT),
                progress: Arc::new(Progress::default()),
            },
            |senders| &senders.reads,
        )
        .unwrap();
    assert!(receive.blocking_recv().is_err());
    let deadline = Instant::now() + WAIT;
    while server.writer.available().is_ok() && Instant::now() < deadline {
        thread::yield_now();
    }
    server.complete.send(true).unwrap();
    assert!(
        put.blocking_recv().is_err(),
        "a waiting answer escaped after a reader failed"
    );
    assert!(matches!(
        server.done.recv_timeout(WAIT).unwrap(),
        Err(ServeError::WriterStopped)
    ));
}

#[test]
fn committed_error_waits_until_transitive_after_runs_are_durable() {
    let mut server = Server::start();
    let mut parent = server.submit_input("defer", Value::Bool(true));
    assert_eq!(server.syncing.recv_timeout(WAIT), Ok(4));
    assert!(matches!(
        parent.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    server.complete.send(true).unwrap();
    assert_eq!(
        parent.blocking_recv().unwrap().unwrap().reply,
        RequestReply::Fresh(Reply::CommittedError("Deferred"))
    );
    assert_eq!(
        server.submit("get").blocking_recv().unwrap().unwrap().reply,
        RequestReply::Fresh(Reply::Answered(Value::Bool(true)))
    );
    server.shutdown();
    server.done.recv_timeout(WAIT).unwrap().unwrap();
}

#[test]
fn writer_callback_waits_until_transitive_after_runs_are_durable() {
    let mut server = Server::start();
    thread::scope(|scope| {
        let writer = server.writer.clone();
        let (finished, result) = mpsc::channel();
        scope.spawn(move || {
            let answer = writer.run(|app, now, seed| {
                App::requests()
                    .iter()
                    .find(|route| route.name == "defer")
                    .unwrap()
                    .run(app, now, seed, &Value::Null)
            });
            finished.send(answer).unwrap();
        });
        assert_eq!(server.syncing.recv_timeout(WAIT), Ok(4));
        assert!(matches!(result.try_recv(), Err(mpsc::TryRecvError::Empty)));
        server.complete.send(true).unwrap();
        assert_eq!(
            result.recv_timeout(WAIT).unwrap(),
            Ok(Reply::Answered(Value::Null))
        );
        assert_eq!(
            server.submit("get").blocking_recv().unwrap().unwrap().reply,
            RequestReply::Fresh(Reply::Answered(Value::Bool(true)))
        );
    });
    server.shutdown();
    server.done.recv_timeout(WAIT).unwrap().unwrap();
}

#[test]
fn startup_reports_the_stored_after_run_that_cannot_progress() {
    let memory = MemoryJournal::new().unwrap();
    let (syncing, _) = mpsc::channel();
    let (complete, flush) = mpsc::channel();
    let (initial_sync, initial_syncing) = mpsc::channel();
    let (initial_complete, initial_flush) = mpsc::channel();
    let mut initial = App::start(
        PausedJournal {
            memory: memory.clone(),
            appended: 0,
            syncing: initial_sync,
            complete: initial_flush,
            reject_after: false,
        },
        mpsc::channel().0,
    );
    initial_complete.send(true).unwrap();
    App::requests()
        .iter()
        .find(|route| route.name == "defer")
        .unwrap()
        .run(&mut initial, 900, 0, &Value::Null);
    assert_eq!(initial_syncing.recv_timeout(WAIT), Ok(2));
    drop(initial);

    let result = serve(
        move |_, _, _| {
            Ok(App::start(
                PausedJournal {
                    memory,
                    appended: 2,
                    syncing,
                    complete: flush,
                    reject_after: true,
                },
                mpsc::channel().0,
            ))
        },
        Contract::new("/api").expose(App::requests().iter().map(|request| request.address)),
        Settings {
            bind: ([127, 0, 0, 1], 0).into(),
            reader_threads: 1,
            ..Settings::default()
        },
        async { tokio::time::sleep(WAIT).await },
    );
    drop(complete);
    let error = result.unwrap_err();
    let message = error.to_string();
    let ServeError::AfterBlocked {
        reaction: "deferred",
        run: 1,
        fault,
    } = error
    else {
        panic!("{message}");
    };
    assert!(fault.persistence_error().is_some());
    assert!(message.contains("After run #1 (\"deferred\")"), "{message}");
    assert!(message.contains(&fault.to_string()), "{message}");
}
