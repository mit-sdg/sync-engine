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
        let (sender, mut queued) = mpsc::channel(1);
        let handle = WriterHandle(
            Arc::new(Queue {
                sender: Mutex::new(Some(sender)),
                admission: Arc::new(Admission {
                    writes: Mutex::new(0),
                    started: AtomicBool::new(true),
                }),
            }),
            thread::current().id(),
        );
        let expired = Instant::now() - Duration::from_secs(1);
        assert!(matches!(
            handle
                .dispatch(&App::requests()[0], Value::Null, expired)
                .await,
            Err(RunError::Unavailable)
        ));
        let Work::Http(work) = queued.try_recv().unwrap() else {
            panic!("expected HTTP work");
        };
        assert!(work.claimed.load(Ordering::Acquire));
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
                    reply: Reply::Answered(Value::Null),
                    now: 0
                }))
                .is_ok()
        );
        assert_eq!(waiting.await.unwrap().reply, Reply::Answered(Value::Null));
    });
}

#[test]
fn a_fault_has_replay_inputs_even_when_its_sent_reply_is_dropped_unread() {
    let log = Log::start(io::sink(), || {}).unwrap();
    let Writer { handle, thread, .. } = spawn(
        |_, _, _| Ok(App::default()),
        4,
        Limits {
            writes: 64,
            age: Duration::from_millis(2),
        },
        Sources::new(Box::new(|| 123), Box::new(|| Ok(456))),
        log,
    )
    .unwrap();
    let limit = Instant::now() + WAIT;
    while !handle.started() {
        assert!(Instant::now() < limit);
        thread::yield_now();
    }
    let (reply, receive) = oneshot::channel();
    handle
        .submit(Work::Http(HttpWork {
            request: &App::requests()[0],
            input: Value::Null,
            reply,
            deadline: limit,
            claimed: Arc::new(AtomicBool::new(false)),
        }))
        .unwrap();
    handle.run(|_, _, _| ()).unwrap();
    assert!(
        !receive.is_empty(),
        "the fault reply must already have been sent"
    );
    drop(receive);
    let replay = handle
        .run(|app, _, _| app.trace(engine::TraceId(0)).unwrap().replay())
        .unwrap();
    assert_eq!(
        replay,
        Some(engine::FaultReplay {
            id: engine::TraceId(0),
            now: 123,
            seed: 456
        })
    );
    handle.close();
    thread.join().unwrap();
}

#[test]
fn a_drain_logs_replay_inputs_for_every_failure_and_retains_the_latest_256() {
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
        fn requests() -> &'static [Request<Self>] {
            &[]
        }

        fn run_after_with(
            &mut self,
            next: impl FnMut(&mut engine::Store) -> Option<(u64, u64)>,
        ) -> Vec<AfterOutcome> {
            self.queue.drain_with(
                &mut self.store,
                &mut self.traces,
                next,
                &engine::wire::WireCx::default(),
                |_| "Fails",
                |_, _| Err(Exit::Aborted("Rejected")),
            )
        }

        fn trace(&self, id: TraceId) -> Option<&Fault> {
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
    let mut app = FailingReactions {
        store,
        queue,
        traces: Traces::default(),
    };
    let mut times = 1..;
    let mut seeds = 1000..;
    let mut sources = Sources::new(
        Box::new(move || times.next().unwrap()),
        Box::new(move || Ok(seeds.next().unwrap())),
    );
    let mut lines = Vec::new();
    after(
        &mut app,
        &mut sources,
        |line| lines.push(line.to_string()),
        |_| Ok(()),
    )
    .unwrap();

    assert!(app.queue.pending(&mut app.store).unwrap().is_empty());
    let failed = app.queue.failed(&mut app.store).unwrap();
    assert_eq!(failed.len(), 256);
    assert!(app.trace(TraceId(0)).is_none());
    for (run, failed) in (1..257).zip(failed) {
        assert_eq!(failed.reaction, "Fails");
        assert_eq!(failed.payload, Value::Integer(run.into()));
        assert!(failed.error.contains("Rejected"));
        assert_eq!((failed.now, failed.seed), (run + 1, run + 1000));
        assert!(app.trace(TraceId(run)).is_some());
    }
    let expected: Vec<_> = (0..257)
        .map(|id| {
            format!(
                "after reaction=\"Fails\" trace={id} now={} seed={}",
                id + 1,
                id + 1000
            )
        })
        .collect();
    assert_eq!(lines, expected);
}

#[test]
fn the_writer_stops_without_draining_an_app_with_a_fatal_fault() {
    struct Stopped(Fault);

    impl Served for Stopped {
        fn requests() -> &'static [Request<Self>] {
            &[]
        }

        fn run_after_with(
            &mut self,
            _: impl FnMut(&mut engine::Store) -> Option<(u64, u64)>,
        ) -> Vec<AfterOutcome> {
            panic!("the stopped app must not drain")
        }

        fn trace(&self, _: engine::TraceId) -> Option<&Fault> {
            None
        }

        fn stopped(&self) -> Option<&Fault> {
            Some(&self.0)
        }
    }

    let mut app = Stopped(Fault::execution("fatal fault"));
    let mut sources = Sources::new(Box::new(|| 0), Box::new(|| Ok(0)));
    let mut lines = Vec::new();
    let result = after(
        &mut app,
        &mut sources,
        |line| lines.push(line.to_string()),
        |_| Ok(()),
    );
    assert!(matches!(result, Err(ServeError::WriterStopped)));
    assert_eq!(lines, ["Composition execution failed (fatal fault)"]);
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
        Limits {
            writes: 64,
            age: Duration::from_millis(2),
        },
        Sources::new(Box::new(|| 0), Box::new(|| Ok(0))),
        Log::start(io::sink(), || {}).unwrap(),
    )
    .unwrap();
    drop(handle);
    runtime().block_on(async { time::timeout(WAIT, done).await.unwrap().unwrap().unwrap() });
    thread.join().unwrap();
}
