use std::{
    future::{Future, poll_fn},
    pin::pin,
    task::Poll,
    time::Duration,
};

use super::*;
use crate::tests::{App, WAIT, runtime};

#[test]
fn deadline_cancels_queued_work_and_waits_for_claimed_work() {
    runtime().block_on(async {
        let (writes, _write_queue) = mpsc::channel(1);
        let (reads, mut queued) = mpsc::channel(1);
        let handle = WriterHandle(Arc::new(Handles(Arc::new(Queue {
            senders: Mutex::new(Some(Senders { writes, reads })),
            started: AtomicBool::new(true),
            has_journal: AtomicBool::new(false),
            release: Release::default(),
            sources: Mutex::new(Sources::new(Box::new(|| 0), Box::new(|| Ok(0)))),
        }))));
        let expired = Instant::now() - Duration::from_secs(1);
        assert!(matches!(
            handle
                .dispatch(&App::requests()[0], Value::Null, None, expired)
                .await,
            Err(DispatchError::Admission(RunError::Unavailable))
        ));
        let work = queued.try_recv().unwrap();
        assert!(work.progress.claimed.load(Ordering::Acquire));
        assert!(work.reply.is_closed());

        let (reply, receive) = oneshot::channel();
        let claimed = AtomicBool::new(true);
        let mut waiting = pin!(wait_for_reply(receive, &claimed, expired));
        poll_fn(|cx| {
            assert!(waiting.as_mut().poll(cx).is_pending());
            Poll::Ready(())
        })
        .await;
        assert!(
            reply
                .send(Some(Finished {
                    reply: RequestReply::Fresh(Reply::Answered(Value::Null)),
                    now: 0
                }))
                .is_ok()
        );
        assert_eq!(
            waiting.await.unwrap().reply,
            RequestReply::Fresh(Reply::Answered(Value::Null))
        );
    });
}

#[test]
fn a_fault_has_replay_inputs_even_when_its_sent_reply_is_dropped_unread() {
    let log = Log::start(io::sink(), || {}).unwrap();
    let Writer { handle, thread, .. } = spawn(
        |_, _, _| Ok(App::default()),
        4,
        1,
        Limits {
            writes: 64,
            age: Duration::from_millis(2),
        },
        Sources::new(Box::new(|| 123), Box::new(|| Ok(456))),
        log,
        Vec::new(),
    )
    .unwrap();
    let limit = Instant::now() + WAIT;
    while !handle.started() {
        assert!(Instant::now() < limit);
        thread::yield_now();
    }
    let (reply, receive) = oneshot::channel();
    let work = RequestWork {
        key: None,
        request: &App::requests()[0],
        input: Value::Null,
        reply,
        delivery: Delivery::Http(limit),
        progress: Arc::new(Progress::default()),
    };
    handle.0.submit(work, |senders| &senders.reads).unwrap();
    while receive.is_empty() {
        assert!(Instant::now() < limit);
        thread::yield_now();
    }
    drop(receive);
    let replay = handle
        .run(|app, _, _| app.trace(engine::TraceId(0)).unwrap().replay())
        .unwrap();
    assert_eq!(
        replay,
        Some(engine::FaultReplay {
            id: engine::TraceId(0),
            now: 123,
            seed: 0
        })
    );
    handle.close();
    thread.join().unwrap();
}

#[test]
fn a_drain_keeps_replay_inputs_for_the_latest_256_failures() {
    use engine::{
        Store, TraceId,
        application::{AfterQueue, Exit, Traces},
    };

    struct FailingReactions {
        store: Store,
        queue: AfterQueue<u64>,
        traces: Traces,
    }

    impl Served for FailingReactions {
        fn store_id(&self) -> Option<[u8; 16]> {
            None
        }

        fn requests() -> &'static [Request<Self>] {
            &[]
        }

        fn has_pending_after(&self) -> bool {
            self.queue.has_pending(&self.store)
        }

        fn run_after_with(
            &mut self,
            next: impl FnMut(&mut engine::Store) -> Option<(u64, u64)>,
        ) -> Vec<AfterOutcome> {
            self.queue.drain_with(
                &mut self.store,
                &self.traces,
                next,
                &engine::wire::WireCx::default(),
                |_| "Fails",
                |_, _| Err(Exit::Aborted("Rejected")),
            )
        }

        fn trace(&self, id: TraceId) -> Option<Fault> {
            self.traces.get(id)
        }
    }

    let mut store = Store::new().unwrap();
    let queue = AfterQueue::new(&mut store).unwrap();
    store
        .flow(0, 0, |flow| {
            for run in 0..257 {
                assert!(queue.enqueue(flow, run));
            }
            Ok::<_, Code>(())
        })
        .unwrap();
    let app = FailingReactions {
        store,
        queue,
        traces: Traces::default(),
    };
    let mut times = 1..;
    let mut seeds = 1000..;
    let log = Log::start(io::sink(), || {}).unwrap();
    let (writes, _write_queue) = mpsc::channel(1);
    let (reads, _read_queue) = mpsc::channel(1);
    let admission = Queue {
        senders: Mutex::new(Some(Senders { writes, reads })),
        started: AtomicBool::new(false),
        has_journal: AtomicBool::new(false),
        release: Release::default(),
        sources: Mutex::new(Sources::new(
            Box::new(move || times.next().unwrap()),
            Box::new(move || Ok(seeds.next().unwrap())),
        )),
    };
    let workers = Workers {
        app: RwLock::new(app),
        turnstile: Mutex::new(()),
        release: &admission.release,
        log: &log,
        admission: &admission,
    };
    let mut batch = Batch::new(
        Limits {
            writes: 64,
            age: Duration::from_millis(2),
        },
        workers.release,
        &log,
    );
    workers.drain(&mut batch).unwrap();
    let app = workers.read().unwrap();
    assert!(app.queue.pending(&app.store).unwrap().is_empty());
    let failed = app.queue.failed(&app.store).unwrap();
    assert_eq!(failed.len(), 256);
    assert!(app.trace(TraceId(0)).is_none());
    for (run, failed) in (1..257).zip(failed) {
        assert_eq!(failed.reaction, "Fails");
        assert_eq!(failed.payload, Value::Integer(run.into()));
        assert!(failed.error.contains("Rejected"));
        assert_eq!((failed.now, failed.seed), (run + 1, run + 1000));
        assert!(app.trace(TraceId(run)).is_some());
    }
}

#[test]
fn a_failed_after_run_logs_its_replay_inputs() {
    let mut line = String::new();
    log_after(
        AfterOutcome::Failed {
            reaction: "Fails",
            watermark: 0,
            trace: engine::TraceId(256),
            now: 257,
            seed: 1256,
        },
        |message| line = message.to_string(),
    );
    assert_eq!(line, "after reaction=\"Fails\" trace=256 now=257 seed=1256");
}

#[test]
fn the_writer_stops_without_draining_an_app_with_a_fatal_fault() {
    struct Stopped(Fault);

    impl Served for Stopped {
        fn store_id(&self) -> Option<[u8; 16]> {
            None
        }

        fn has_pending_after(&self) -> bool {
            false
        }

        fn requests() -> &'static [Request<Self>] {
            &[]
        }

        fn run_after_with(
            &mut self,
            _: impl FnMut(&mut engine::Store) -> Option<(u64, u64)>,
        ) -> Vec<AfterOutcome> {
            panic!("the stopped app must not drain")
        }

        fn trace(&self, _: engine::TraceId) -> Option<Fault> {
            None
        }

        fn stopped(&self) -> Option<&Fault> {
            Some(&self.0)
        }
    }

    let Writer {
        handle,
        done,
        thread,
    } = spawn(
        |_, _, _| Ok(Stopped(Fault::execution("fatal fault"))),
        1,
        1,
        Limits {
            writes: 64,
            age: Duration::from_millis(2),
        },
        Sources::new(Box::new(|| 0), Box::new(|| Ok(0))),
        Log::start(io::sink(), || {}).unwrap(),
        Vec::new(),
    )
    .unwrap();
    assert!(matches!(
        runtime().block_on(done).unwrap(),
        Err(ServeError::WriterStopped)
    ));
    drop(handle);
    thread.join().unwrap();
}

#[test]
fn dropping_the_last_handle_stops_an_idle_writer() {
    let Writer {
        handle,
        done,
        thread,
    } = spawn(
        |_, _, _| Ok(App::default()),
        1,
        1,
        Limits {
            writes: 64,
            age: Duration::from_millis(2),
        },
        Sources::new(Box::new(|| 0), Box::new(|| Ok(0))),
        Log::start(io::sink(), || {}).unwrap(),
        Vec::new(),
    )
    .unwrap();
    drop(handle);
    runtime().block_on(async { time::timeout(WAIT, done).await.unwrap().unwrap().unwrap() });
    thread.join().unwrap();
}

#[test]
fn a_waiting_writer_closes_the_turnstile_to_overlapping_readers() {
    let admission = Queue {
        senders: Mutex::new(None),
        started: AtomicBool::new(false),
        has_journal: AtomicBool::new(false),
        release: Release::default(),
        sources: Mutex::new(Sources::new(Box::new(|| 0), Box::new(|| Ok(0)))),
    };
    let log = Log::start(io::sink(), || {}).unwrap();
    let workers = Workers {
        app: RwLock::new(App::default()),
        turnstile: Mutex::new(()),
        release: &admission.release,
        log: &log,
        admission: &admission,
    };
    thread::scope(|scope| {
        let first = workers.read_request().unwrap();
        let overlapping = workers.read_request().unwrap();
        let (entered, entries) = channel();
        let writer = entered.clone();
        let workers = &workers;
        scope.spawn(move || {
            let _app = workers.write().unwrap();
            writer.send("writer").unwrap();
        });

        let deadline = Instant::now() + WAIT;
        while workers.turnstile.try_lock().is_ok() {
            assert!(
                Instant::now() < deadline,
                "waiting writer never closed the turnstile"
            );
            thread::yield_now();
        }
        scope.spawn(move || {
            let _app = workers.read_request().unwrap();
            entered.send("reader").unwrap();
        });
        drop(first);
        assert!(entries.try_recv().is_err());
        drop(overlapping);
        assert_eq!(entries.recv_timeout(WAIT), Ok("writer"));
        assert_eq!(entries.recv_timeout(WAIT), Ok("reader"));
    });
}
