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
    fn start() -> Self {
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
            .open_journal(
                Box::new(MemoryJournal::default()),
                &WireCx::default(),
                schema,
                &[],
            )
            .unwrap();
        store.startup(0, 0, |_| Ok::<_, Code>(())).unwrap();
        Self { store, row }
    }
}

impl Served for App {
    fn requests() -> &'static [Request<Self>] {
        static REQUESTS: LazyLock<[Request<App>; 2]> = LazyLock::new(|| {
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
                        app.store.read(now, |_| Ok::<_, Code>(())).unwrap();
                        Reply::Answered(Value::Integer(committed.into()))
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
    let work = HttpWork {
        request,
        input: Value::Null,
        reply,
        deadline: Instant::now() + Duration::from_secs(60),
        claimed: Arc::new(AtomicBool::new(false)),
    };
    if request.reader().is_some() {
        writer.0.submit(work, |senders| &senders.reads).unwrap();
    } else {
        writer
            .0
            .submit(Work::Http(work), |senders| &senders.writes)
            .unwrap();
    }
    receive
}

fn int(finished: &Finished) -> u64 {
    match &finished.reply {
        Reply::Answered(Value::Integer(n)) => u64::try_from(*n).unwrap(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn commit_time_follows_serialization_order() {
    const ROUNDS: usize = 3000;
    let (listening, bound) = mpsc::channel();
    let (stop, shutdown) = oneshot::channel::<()>();
    let clock = Arc::new(AtomicU64::new(1));
    let tick = Arc::clone(&clock);
    let server = thread::spawn(move || {
        serve(
            move |_, _, _| Ok(App::start()),
            Contract::new("/api"),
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
                            (int(&f), f.now)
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
    for (watermark, now) in reads.into_iter().flatten() {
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
}
