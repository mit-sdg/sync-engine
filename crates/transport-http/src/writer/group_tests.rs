use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    sync::{LazyLock, mpsc},
    time::Duration,
};

use engine::{
    CommitSequences, Failure, Key, Relations, Single, TraceId,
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
}

impl Journal for PausedJournal {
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
        self.memory.checkpoint(snapshot)
    }
}

struct App {
    store: Store,
    row: Single<Value>,
    after: AfterQueue<Value>,
    wire: WireCx,
    traces: Traces,
}

impl App {
    fn start(journal: PausedJournal) -> Self {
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
        }
    }
}

impl Served for App {
    fn requests() -> &'static [Request<Self>] {
        static REQUESTS: LazyLock<[Request<App>; 4]> = LazyLock::new(|| {
            [
                Request::new(
                    "put",
                    "/put",
                    &[],
                    Shape::Row(vec![]),
                    Shape::Null,
                    true,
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
                Request::new(
                    "get",
                    "/get",
                    &[],
                    Shape::Row(vec![]),
                    Shape::Boolean,
                    false,
                    |app: &mut App, now, _, _| {
                        let present = app
                            .store
                            .read(now, |flow| Ok::<_, Code>(app.row.get(flow).is_some()))
                            .unwrap();
                        Reply::Answered(Value::Bool(present))
                    },
                ),
                Request::new(
                    "once",
                    "/once",
                    &["AlreadySet"],
                    Shape::Row(vec![]),
                    Shape::Null,
                    true,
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
                Request::new(
                    "defer",
                    "/defer",
                    &[],
                    Shape::Row(vec![]),
                    Shape::Null,
                    true,
                    |app: &mut App, now, seed, _| {
                        app.store
                            .flow(now, seed, |flow| {
                                for _ in 0..2 {
                                    assert!(
                                        app.after.enqueue(flow, after_envelope("deferred", 1, []))
                                    );
                                }
                                Ok::<_, Code>(())
                            })
                            .unwrap();
                        Reply::Answered(Value::Null)
                    },
                ),
            ]
        });
        &*REQUESTS
    }

    fn run_after_with(
        &mut self,
        next: impl FnMut(&mut Store) -> Option<(u64, u64)>,
    ) -> Vec<AfterOutcome> {
        self.after.drain_with(
            &mut self.store,
            &mut self.traces,
            next,
            &self.wire,
            |_| "deferred",
            |_, _| Ok(()),
        )
    }

    fn sequences(&self) -> CommitSequences {
        self.store.sequences()
    }

    fn set_commit_mode(&mut self, mode: CommitMode) {
        self.store.set_commit_mode(mode);
    }

    fn sync(&mut self) -> Result<u64, Fault> {
        self.store.sync()
    }

    fn stopped(&self) -> Option<&Fault> {
        self.store.stopped()
    }

    fn trace(&self, _: TraceId) -> Option<&Fault> {
        None
    }
}

struct Server {
    addr: SocketAddr,
    writer: WriterHandle<App>,
    stop: Option<oneshot::Sender<()>>,
    done: mpsc::Receiver<Result<(), ServeError>>,
    syncing: mpsc::Receiver<u64>,
    complete: mpsc::Sender<bool>,
}

impl Server {
    fn start() -> Self {
        let (listening, bound) = mpsc::channel();
        let (stop, shutdown) = oneshot::channel();
        let (syncing, sync_event) = mpsc::channel();
        let (complete, flush) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        thread::spawn(move || {
            let settings = Settings {
                bind: ([127, 0, 0, 1], 0).into(),
                queue_size: 128,
                commit_batch_age: Duration::from_secs(30),
                on_listening: Box::new(move |addr, writer| listening.send((addr, writer)).unwrap()),
                ..Settings::default()
            };
            let result = serve(
                move |_, _, _| {
                    Ok(App::start(PausedJournal {
                        memory: MemoryJournal::default(),
                        appended: 0,
                        syncing,
                        complete: flush,
                    }))
                },
                Contract::new("/api"),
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
            .submit(Work::Local(Box::new(move |_, _, _| {
                wait.recv_timeout(WAIT).unwrap();
                Box::new(|| {})
            })))
            .unwrap();
        go
    }

    fn submit(&self, name: &str) -> oneshot::Receiver<Option<Finished>> {
        let request = App::requests()
            .iter()
            .find(|request| request.name == name)
            .unwrap();
        let (reply, receive) = oneshot::channel();
        self.writer
            .submit(Work::Http(HttpWork {
                request,
                input: Value::Null,
                reply,
                deadline: Instant::now() + WAIT,
                claimed: Arc::new(AtomicBool::new(false)),
            }))
            .unwrap();
        receive
    }
}

#[test]
fn writes_and_observing_reads_and_refusals_wait_for_sync_even_during_shutdown() {
    for success in [true, false] {
        let mut server = Server::start();
        let go = server.hold_writer();
        let durable_read = server.submit("get");
        let mut pending = [
            (server.submit("put"), Reply::Answered(Value::Null)),
            (server.submit("get"), Reply::Answered(Value::Bool(true))),
            (server.submit("once"), Reply::Failed("AlreadySet")),
            (server.submit("put"), Reply::Answered(Value::Null)),
        ];

        go.send(()).unwrap();
        assert_eq!(server.syncing.recv_timeout(WAIT).unwrap(), 3);
        assert_eq!(
            durable_read.blocking_recv().unwrap().unwrap().reply,
            Reply::Answered(Value::Bool(false))
        );
        for (receive, _) in &mut pending {
            assert!(matches!(
                receive.try_recv(),
                Err(oneshot::error::TryRecvError::Empty)
            ));
        }
        let queued = server.submit("get");
        server.shutdown();
        server.complete.send(success).unwrap();
        for (receive, reply) in pending
            .into_iter()
            .chain([(queued, Reply::Answered(Value::Bool(true)))])
        {
            if success {
                assert_eq!(receive.blocking_recv().unwrap().unwrap().reply, reply);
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
fn a_lone_write_syncs_without_waiting_for_more_work_and_failure_answers_http_500() {
    let server = Server::start();
    let mut conn = TcpStream::connect(server.addr).unwrap();
    conn.set_read_timeout(Some(WAIT)).unwrap();
    conn.write_all(b"POST /api/put HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}").unwrap();
    assert_eq!(server.syncing.recv_timeout(WAIT).unwrap(), 2);
    server.complete.send(false).unwrap();
    let mut response = String::new();
    conn.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 500 "), "{response}");
    assert!(response.contains("InternalError"));
    assert!(matches!(
        server.done.recv_timeout(WAIT).unwrap(),
        Err(ServeError::WriterStopped)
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
            Reply::Answered(Value::Null)
        );
    }
    server.shutdown();
    server.done.recv_timeout(WAIT).unwrap().unwrap();
}

#[test]
fn shutdown_syncs_every_after_run_before_exiting() {
    let mut server = Server::start();
    let answer = server.submit("defer");
    assert_eq!(server.syncing.recv_timeout(WAIT).unwrap(), 2);
    server.shutdown();
    server.complete.send(true).unwrap();
    assert_eq!(
        answer.blocking_recv().unwrap().unwrap().reply,
        Reply::Answered(Value::Null)
    );
    for sequence in [3, 4] {
        assert_eq!(server.syncing.recv_timeout(WAIT).unwrap(), sequence);
        assert!(matches!(
            server.done.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
        server.complete.send(true).unwrap();
    }
    server.done.recv_timeout(WAIT).unwrap().unwrap();
}

#[test]
fn failed_release_never_advances() {
    let release = Release::new();
    let (first, pending) = oneshot::channel();
    release.register(
        1,
        Box::new(move || {
            let _ = first.send(());
        }),
    );
    release.fail();
    release.advance(1);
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
