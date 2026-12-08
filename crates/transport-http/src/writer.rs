mod batch;
mod release;

use std::{
    fmt, io,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::channel,
    },
    thread,
};

use engine::{
    Code, CommitMode, EntropyUnavailable, Fault, Reply, Request, Served, Store,
    application::AfterOutcome, wire::Value,
};
use tokio::{
    sync::{mpsc, oneshot},
    time::{self, Instant},
};

use crate::{ServeError, log::Log};
use batch::Batch;
pub(crate) use batch::Limits;
use release::{Answer, Release};

pub(crate) type Entropy = fn(&mut [u8]) -> Result<(), EntropyUnavailable>;

type Local<A> = Box<dyn FnOnce(&mut A, u64, u64) -> Answer + Send>;

enum Work<A: 'static> {
    Http(HttpWork<A>),
    Local(Local<A>),
}

impl<A> Work<A> {
    fn may_write(&self) -> bool {
        match self {
            Self::Http(work) => work.request.writes,
            Self::Local(_) => true,
        }
    }
}

struct HttpWork<A: 'static> {
    pub request: &'static Request<A>,
    pub input: Value,
    pub reply: oneshot::Sender<Option<Finished>>,
    pub deadline: Instant,
    pub claimed: Arc<AtomicBool>,
}

pub(crate) struct Finished {
    pub reply: Reply<Value, Code>,
    pub now: u64,
}

pub(crate) struct Sources {
    clock: Box<dyn FnMut() -> u64 + Send>,
    seed: Box<dyn FnMut() -> Result<u64, io::Error> + Send>,
    now: u64,
}

impl Sources {
    pub fn new(
        clock: Box<dyn FnMut() -> u64 + Send>,
        seed: Box<dyn FnMut() -> Result<u64, io::Error> + Send>,
    ) -> Self {
        Self {
            clock,
            seed,
            now: 0,
        }
    }

    fn next(&mut self) -> Result<(u64, u64), ServeError> {
        self.now = self.now.max((self.clock)());
        Ok((self.now, (self.seed)()?))
    }
}

/// Failure to admit or complete in-process work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunError {
    Unavailable,
    Full,
    Stopped,
    Reentrant,
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "Writer is starting or shutting down",
            Self::Full => "Writer queue is full",
            Self::Stopped => "Writer stopped",
            Self::Reentrant => "Writer cannot wait on its own queue",
        })
    }
}

impl std::error::Error for RunError {}

#[derive(Default)]
struct Admission {
    writes: Mutex<usize>,
    started: AtomicBool,
}

impl Admission {
    fn writes_waiting(&self) -> Result<bool, ServeError> {
        let writes = self.writes.lock().map_err(|_| ServeError::WriterStopped)?;
        Ok(*writes != 0)
    }

    fn take<A>(&self, work: &Work<A>) -> Result<(), ServeError> {
        if work.may_write() {
            let mut writes = self.writes.lock().map_err(|_| ServeError::WriterStopped)?;
            *writes -= 1;
        }
        Ok(())
    }
}

struct Queue<A: 'static> {
    sender: Mutex<Option<mpsc::Sender<Work<A>>>>,
    admission: Arc<Admission>,
}

/// A shared handle to the app writer.
pub struct WriterHandle<A: 'static>(Arc<Queue<A>>, thread::ThreadId);

impl<A> Clone for WriterHandle<A> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0), self.1)
    }
}

impl<A> WriterHandle<A> {
    /// Runs in-process work with the writer's flow time and seed.
    pub fn run<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut A, u64, u64) -> R + Send + 'static,
    ) -> Result<R, RunError> {
        if thread::current().id() == self.1 {
            return Err(RunError::Reentrant);
        }
        let (reply, receive) = channel();
        self.submit(Work::Local(Box::new(move |app, now, seed| {
            let value = work(app, now, seed);
            Box::new(move || {
                let _ = reply.send(value);
            })
        })))?;
        receive.recv().map_err(|_| RunError::Stopped)
    }

    pub(crate) fn started(&self) -> bool {
        self.0.admission.started.load(Ordering::Acquire)
    }

    pub(crate) fn close(&self) {
        if let Ok(mut sender) = self.0.sender.lock() {
            sender.take();
        }
    }

    pub(crate) fn available(&self) -> Result<(), RunError> {
        let sender = self.0.sender.lock().map_err(|_| RunError::Stopped)?;
        self.available_sender(sender.as_ref()).map(|_| ())
    }

    pub(crate) async fn dispatch(
        &self,
        request: &'static Request<A>,
        input: Value,
        deadline: Instant,
    ) -> Result<Finished, RunError> {
        let (reply, receive) = oneshot::channel();
        let claimed = Arc::new(AtomicBool::new(false));
        self.submit(Work::Http(HttpWork {
            request,
            input,
            reply,
            deadline,
            claimed: Arc::clone(&claimed),
        }))?;
        wait_for_reply(receive, &claimed, deadline).await
    }

    fn submit(&self, work: Work<A>) -> Result<(), RunError> {
        let sender = self.0.sender.lock().map_err(|_| RunError::Stopped)?;
        let sender = self.available_sender(sender.as_ref())?;
        let mut waiting = self
            .0
            .admission
            .writes
            .lock()
            .map_err(|_| RunError::Stopped)?;
        let writes = work.may_write();
        sender.try_send(work).map_err(|error| match error {
            mpsc::error::TrySendError::Closed(_) => RunError::Stopped,
            mpsc::error::TrySendError::Full(_) => RunError::Full,
        })?;
        *waiting += usize::from(writes);
        Ok(())
    }

    fn available_sender<'a>(
        &self,
        sender: Option<&'a mpsc::Sender<Work<A>>>,
    ) -> Result<&'a mpsc::Sender<Work<A>>, RunError> {
        let sender = sender.ok_or(RunError::Unavailable)?;
        if sender.is_closed() {
            return Err(RunError::Stopped);
        }
        if !self.started() {
            return Err(RunError::Unavailable);
        }
        Ok(sender)
    }
}

async fn wait_for_reply(
    mut receive: oneshot::Receiver<Option<Finished>>,
    claimed: &AtomicBool,
    deadline: Instant,
) -> Result<Finished, RunError> {
    let result = match time::timeout_at(deadline, &mut receive).await {
        Ok(result) => result,
        Err(_) if claimed.swap(true, Ordering::AcqRel) => receive.await,
        Err(_) => return Err(RunError::Unavailable),
    };
    result
        .map_err(|_| RunError::Stopped)?
        .ok_or(RunError::Unavailable)
}

pub(crate) struct Writer<A: 'static> {
    pub handle: WriterHandle<A>,
    pub done: oneshot::Receiver<Result<(), ServeError>>,
    pub thread: thread::JoinHandle<()>,
}

pub(crate) fn spawn<A: Served>(
    start: impl FnOnce(u64, u64, Entropy) -> Result<A, Fault> + Send + 'static,
    queue_size: usize,
    limits: Limits,
    sources: Sources,
    log: Log,
) -> io::Result<Writer<A>> {
    let (sender, queue) = mpsc::channel(queue_size);
    let (finished, done) = oneshot::channel();
    let writer = Arc::new(Admission::default());
    let handle = Arc::new(Queue {
        sender: Mutex::new(Some(sender)),
        admission: Arc::clone(&writer),
    });
    let thread = thread::Builder::new()
        .name("app-writer".into())
        .spawn(move || {
            log.route_panics();
            let release = Release::new();
            let batch = Batch::new(limits, &release, &log);
            let result = catch_unwind(AssertUnwindSafe(|| {
                run(start, &writer, queue, sources, &log, &release, batch)
            }))
            .unwrap_or(Err(ServeError::WriterStopped));
            if result.is_err() {
                release.fail();
                log.write(format_args!("application writer stopped"));
            }
            let _ = finished.send(result);
        })?;
    let handle = WriterHandle(handle, thread.thread().id());
    Ok(Writer {
        handle,
        done,
        thread,
    })
}

fn run<A: Served>(
    start: impl FnOnce(u64, u64, Entropy) -> Result<A, Fault>,
    admission: &Admission,
    mut queue: mpsc::Receiver<Work<A>>,
    mut sources: Sources,
    log: &Log,
    release: &Release,
    mut batch: Batch<'_>,
) -> Result<(), ServeError> {
    let (now, seed) = sources.next()?;
    let mut app = start(now, seed, |bytes| {
        getrandom::fill(bytes).map_err(|_| EntropyUnavailable)
    })
    .map_err(|fault| ServeError::Startup(fault.to_string()))?;
    release.advance(app.sequences().durable);
    app.set_commit_mode(CommitMode::Grouped);

    drain(&mut app, &mut sources, log, &mut batch, admission)?;
    batch.check(app.sequences(), false, || app.sync())?;
    admission.started.store(true, Ordering::Release);
    loop {
        let work = match queue.try_recv() {
            Ok(work) => work,
            Err(_) => {
                batch.check(app.sequences(), false, || app.sync())?;
                let Some(work) = queue.blocking_recv() else {
                    break;
                };
                work
            }
        };
        // The dequeued work still counts as waiting until it can run.
        batch.check(app.sequences(), admission.writes_waiting()?, || app.sync())?;
        admission.take(&work)?;
        let (watermark, answer): (_, Answer) = match work {
            Work::Http(work) => {
                if work.reply.is_closed() || work.claimed.swap(true, Ordering::AcqRel) {
                    continue;
                }
                if Instant::now() >= work.deadline {
                    let _ = work.reply.send(None);
                    continue;
                }
                let (now, seed) = sources.next()?;
                let reply = work.request.run(&mut app, now, seed, &work.input);
                if let Reply::Faulted(trace) = reply {
                    log.write(format_args!(
                        "application fault trace={} request={:?} now={now} seed={seed}",
                        trace.0, work.request.name,
                    ));
                }
                // A refused or faulted request leaves committed at its starting sequence.
                (
                    app.sequences().committed,
                    Box::new(move || {
                        let _ = work.reply.send(Some(Finished { reply, now }));
                    }),
                )
            }
            Work::Local(work) => {
                batch.check(app.sequences(), false, || app.sync())?;
                let (now, seed) = sources.next()?;
                let before = app.sequences().durable;
                app.set_commit_mode(CommitMode::Immediate);
                let answer = work(&mut app, now, seed);
                app.set_commit_mode(CommitMode::Grouped);
                batch.immediate(before, app.sequences().durable);
                (app.sequences().committed, answer)
            }
        };
        check_stopped(&app, |message| log.write(message))?;
        release.register(watermark, answer);
        batch.check(app.sequences(), admission.writes_waiting()?, || app.sync())?;
        drain(&mut app, &mut sources, log, &mut batch, admission)?;
        batch.check(app.sequences(), admission.writes_waiting()?, || app.sync())?;
    }
    Ok(())
}

fn drain<A: Served>(
    app: &mut A,
    sources: &mut Sources,
    log: &Log,
    batch: &mut Batch<'_>,
    admission: &Admission,
) -> Result<(), ServeError> {
    after(
        app,
        sources,
        |message| log.write(message),
        |store| {
            batch.check(store.sequences(), admission.writes_waiting()?, || {
                store.sync()
            })
        },
    )
}

fn check_stopped<A: Served>(
    app: &A,
    mut log: impl FnMut(fmt::Arguments<'_>),
) -> Result<(), ServeError> {
    if let Some(fault) = app.stopped() {
        log(format_args!("{fault}"));
        return Err(ServeError::WriterStopped);
    }
    Ok(())
}

fn after<A: Served>(
    app: &mut A,
    sources: &mut Sources,
    mut log: impl FnMut(fmt::Arguments<'_>),
    mut before: impl FnMut(&mut Store) -> Result<(), ServeError>,
) -> Result<(), ServeError> {
    check_stopped(app, &mut log)?;
    let mut error = Ok(());
    let outcomes = app.run_after_with(|store| match before(store).and_then(|()| sources.next()) {
        Ok(input) => Some(input),
        Err(failure) => {
            error = Err(failure);
            None
        }
    });
    for outcome in outcomes {
        if let AfterOutcome::Failed {
            reaction,
            trace,
            now,
            seed,
            ..
        } = outcome
        {
            log(format_args!(
                "after reaction={reaction:?} trace={} now={now} seed={seed}",
                trace.0,
            ));
        }
    }
    check_stopped(app, &mut log)?;
    error
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod group_tests;
