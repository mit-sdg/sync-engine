use std::{
    sync::{LazyLock, atomic::AtomicU64, mpsc},
    time::Duration,
};

use engine::{
    Key, Relations, Single, Store, TraceId,
    persistence::{Block, BlockKind, MemoryJournal, SchemaDescription},
    wire::{Shape, WireCx},
};

use super::*;
use crate::{Contract, Settings, serve, tests::WAIT};

struct App {
    store: Store,
    row: Single<Value>,
}

impl App {
    fn from_journal(journal: MemoryJournal, now: u64) -> Self {
        let mut store = Store::new().unwrap();
        const ROW: Key = Key::new("Row");
        let relations = Relations::new(&mut store, &[ROW]);
        let row = Single::<Value>::new(&mut store, relations, ROW, |_, _| {});
        row.persist(&mut store, "Example.Row");
        let schema = SchemaDescription {
            blocks: vec![Block {
                name: "Example.Row".into(),
                kind: BlockKind::Singleton { required: false },
                row: Default::default(),
            }],
            ..Default::default()
        };
        let mut store = store
            .open_journal(Box::new(journal), &WireCx::default(), schema, &[])
            .unwrap();
        store.startup(now, 0, |_| Ok::<_, Code>(())).unwrap();
        Self { store, row }
    }
}

impl Served for App {
    fn store_id(&self) -> Option<[u8; 16]> {
        self.store.store_id()
    }

    fn requests() -> &'static [Request<Self>] {
        static REQUESTS: LazyLock<[Request<App>; 3]> = LazyLock::new(|| {
            [
                Request::write(
                    "put",
                    "/put",
                    &[],
                    Shape::Row(vec![]),
                    Shape::Any,
                    |app: &mut App, now, seed, _| {
                        app.store
                            .flow(now, seed, |flow| {
                                app.row.tx(flow).set(Value::Integer(now.into()));
                                Ok::<_, Code>(())
                            })
                            .unwrap();
                        Reply::Answered(Value::Integer(app.store.sequences().committed.into()))
                    },
                ),
                Request::read(
                    "get",
                    "/get",
                    &[],
                    Shape::Row(vec![]),
                    Shape::Any,
                    |app: &App, now, _| {
                        let committed = app.store.sequences().committed;
                        let effective = app
                            .store
                            .read(now, |flow| Ok::<_, Code>(flow.now().0))
                            .unwrap();
                        Reply::Answered(Value::List(vec![
                            Value::Integer(committed.into()),
                            Value::Integer(effective.into()),
                        ]))
                    },
                ),
                Request::read(
                    "time",
                    "/time",
                    &[],
                    Shape::Null,
                    Shape::Integer,
                    |app: &App, now, _| {
                        let now = app
                            .store
                            .read(now, |flow| Ok::<_, Code>(flow.now().0))
                            .unwrap();
                        Reply::Answered(Value::Integer(now.into()))
                    },
                ),
            ]
        });
        &*REQUESTS
    }
    fn run_after_with(
        &mut self,
        _: impl FnMut(&mut Store) -> Option<(u64, u64)>,
    ) -> Vec<AfterOutcome> {
        Vec::new()
    }
    fn has_pending_after(&self) -> bool {
        false
    }
    fn sequences(&self) -> CommitSequences {
        self.store.sequences()
    }
    fn committed_now(&self) -> u64 {
        self.store.committed_now()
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

use engine::CommitSequences;

fn submit(writer: &WriterHandle<App>, name: &str) -> oneshot::Receiver<Option<Finished>> {
    let request = App::requests()
        .iter()
        .find(|request| request.name == name)
        .unwrap();
    let (reply, receive) = oneshot::channel();
    let work = RequestWork {
        key: None,
        request,
        input: Value::Null,
        reply,
        delivery: Delivery::Http(Instant::now() + Duration::from_secs(60)),
        progress: Arc::new(Progress::default()),
    };
    if request.reader().is_some() {
        writer.0.submit(work, |senders| &senders.reads).unwrap();
    } else {
        writer
            .0
            .submit(Work::Request(work), |senders| &senders.writes)
            .unwrap();
    }
    receive
}

fn int(finished: &Finished) -> u64 {
    match &finished.reply {
        RequestReply::Fresh(Reply::Answered(Value::Integer(n))) => u64::try_from(*n).unwrap(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn commit_time_follows_serialization_order() {
    check_serialization_order(MemoryJournal::new().unwrap());
}

#[test]
fn commit_time_follows_serialization_order_after_restart() {
    let journal = MemoryJournal::new().unwrap();
    drop(App::from_journal(journal.clone(), 1_000_000));
    check_serialization_order(journal);
}

fn check_serialization_order(journal: MemoryJournal) {
    const ROUNDS: usize = 3000;
    let (listening, bound) = mpsc::channel();
    let (stop, shutdown) = oneshot::channel::<()>();
    let clock = Arc::new(AtomicU64::new(1));
    let tick = Arc::clone(&clock);
    let server = thread::spawn(move || {
        serve(
            move |_, _, _| Ok(App::from_journal(journal, 0)),
            Contract::new("/api").expose(App::requests().iter().map(|request| request.address)),
            Settings {
                bind: ([127, 0, 0, 1], 0).into(),
                queue_size: 1024,
                reader_threads: 8,
                clock: Box::new(move || tick.fetch_add(1, Ordering::SeqCst)),
                seed: Box::new(|| Ok(0)),
                on_listening: Box::new(move |_, writer| listening.send(writer).unwrap()),
                ..Settings::default()
            },
            async {
                let _ = shutdown.await;
            },
        )
        .unwrap();
    });
    let writer = bound.recv_timeout(WAIT).unwrap();
    let deadline = Instant::now() + WAIT;
    while !writer.started() {
        assert!(Instant::now() < deadline);
        thread::yield_now();
    }
    // (watermark, now) for reads; (sequence, now) for writes.
    let (reads, writes) = thread::scope(|scope| {
        let readers: Vec<_> = (0..12)
            .map(|_| {
                let writer = writer.clone();
                scope.spawn(move || {
                    (0..ROUNDS)
                        .map(|_| {
                            let f = submit(&writer, "get").blocking_recv().unwrap().unwrap();
                            let RequestReply::Fresh(Reply::Answered(Value::List(parts))) = &f.reply
                            else {
                                panic!("{:?}", f.reply)
                            };
                            let [Value::Integer(watermark), Value::Integer(now)] = parts.as_slice()
                            else {
                                panic!("{parts:?}")
                            };
                            (
                                (*watermark).try_into().unwrap(),
                                (*now).try_into().unwrap(),
                                f.now,
                            )
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let writers: Vec<_> = (0..4)
            .map(|_| {
                let writer = writer.clone();
                scope.spawn(move || {
                    (0..ROUNDS / 4)
                        .map(|round| {
                            if round % 2 == 0 {
                                let f = submit(&writer, "put").blocking_recv().unwrap().unwrap();
                                (int(&f), f.now)
                            } else {
                                writer
                                    .run(|app, now, seed| {
                                        let request = &App::requests()[0];
                                        let value = request.run(app, now, seed, &Value::Null);
                                        let Reply::Answered(Value::Integer(sequence)) = value
                                        else {
                                            panic!("{value:?}")
                                        };
                                        (sequence.try_into().unwrap(), now)
                                    })
                                    .unwrap()
                            }
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        (
            readers
                .into_iter()
                .map(|j| j.join().unwrap())
                .collect::<Vec<_>>(),
            writers
                .into_iter()
                .map(|j| j.join().unwrap())
                .collect::<Vec<_>>(),
        )
    });
    stop.send(()).unwrap();
    server.join().unwrap();
    let mut write_now: Vec<(u64, u64)> = writes.into_iter().flatten().collect();
    write_now.sort_unstable();
    // suffix minimum of commit time over sequences > s
    let mut suffix_min = vec![u64::MAX; write_now.len() + 1];
    for i in (0..write_now.len()).rev() {
        suffix_min[i] = suffix_min[i + 1].min(write_now[i].1);
    }
    let mut anomalies = Vec::new();
    let mut total = 0;
    let mut reported_time_mismatches = 0;
    for (watermark, now, reported) in reads.into_iter().flatten() {
        if now != reported {
            reported_time_mismatches += 1;
        }
        total += 1;
        let index = write_now.partition_point(|(seq, _)| *seq <= watermark);
        if suffix_min[index] < now {
            anomalies.push((watermark, now, suffix_min[index]));
        }
    }
    eprintln!(
        "reads={total} writes={} anomalies={} first={:?}",
        write_now.len(),
        anomalies.len(),
        anomalies.first()
    );
    assert!(
        anomalies.is_empty(),
        "a read at now N missed a write later committed at now < N"
    );
    assert_eq!(
        reported_time_mismatches, 0,
        "reported read time differs from its flow"
    );
}

#[test]
fn recovered_commit_time_is_used_by_reads_and_writes() {
    let journal = MemoryJournal::new().unwrap();
    let mut before = App::from_journal(journal.clone(), 0);
    App::requests()[0].run(&mut before, 900, 0, &Value::Null);
    drop(before);
    let writer = spawn(
        move |now, _, _| Ok(App::from_journal(journal, now)),
        16,
        2,
        Limits {
            writes: 1,
            age: Duration::from_secs(1),
        },
        Sources::new(Box::new(|| 100), Box::new(|| Ok(0))),
        Log::start(io::sink(), || {}).unwrap(),
        Vec::new(),
    )
    .unwrap();
    let deadline = Instant::now() + WAIT;
    while !writer.handle.started() {
        assert!(Instant::now() < deadline);
        thread::yield_now();
    }
    let read = submit(&writer.handle, "time")
        .blocking_recv()
        .unwrap()
        .unwrap();
    let write = submit(&writer.handle, "put")
        .blocking_recv()
        .unwrap()
        .unwrap();
    let stored = writer
        .handle
        .run_shared(|app, _, _| {
            app.store
                .read(0, |flow| Ok::<_, Code>(app.row.get(flow).cloned()))
                .unwrap()
        })
        .unwrap();
    writer.handle.close();
    writer.thread.join().unwrap();
    assert_eq!(
        (int(&read), read.now, write.now, stored),
        (900, 900, 900, Some(Value::Integer(900)))
    );
}
