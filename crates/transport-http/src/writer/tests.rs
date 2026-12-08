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
        let handle = WriterHandle(Arc::new(Queue {
            sender: Mutex::new(Some(sender)),
            started: Arc::new(AtomicBool::new(true)),
            thread: thread::current().id(),
        }));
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
    let (log, _) = Log::start(io::sink()).unwrap();
    let Writer { handle, thread, .. } = spawn(
        |_, _, _| Ok(App::default()),
        4,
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
