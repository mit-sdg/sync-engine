use std::{
    fmt, io,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::sync_channel,
    },
    thread,
};

use engine::{
    Code, EntropyUnavailable, Fault, Reply, Request, Served, application::AfterOutcome, wire::Value,
};
use tokio::{
    sync::{mpsc, oneshot},
    time::{self, Instant},
};

use crate::{ServeError, log::Log};

pub(crate) type Entropy = fn(&mut [u8]) -> Result<(), EntropyUnavailable>;

type Local<A> = Box<dyn FnOnce(&mut A, u64, u64) + Send>;

enum Work<A: 'static> {
    Http(HttpWork<A>),
    Local(Local<A>),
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

struct Queue<A: 'static> {
    sender: Mutex<Option<mpsc::Sender<Work<A>>>>,
    started: Arc<AtomicBool>,
    thread: thread::ThreadId,
}

/// A shared handle to the app writer.
pub struct WriterHandle<A: 'static>(Arc<Queue<A>>);

impl<A> Clone for WriterHandle<A> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<A> WriterHandle<A> {
    /// Runs in-process work with the writer's flow time and seed.
    pub fn run<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut A, u64, u64) -> R + Send + 'static,
    ) -> Result<R, RunError> {
        if thread::current().id() == self.0.thread {
            return Err(RunError::Reentrant);
        }
        let (reply, receive) = sync_channel(1);
        self.submit(Work::Local(Box::new(move |app, now, seed| {
            let _ = reply.send(work(app, now, seed));
        })))?;
        receive.recv().map_err(|_| RunError::Stopped)
    }

    pub(crate) fn started(&self) -> bool {
        self.0.started.load(Ordering::Acquire)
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
        let result = {
            let sender = self.0.sender.lock().map_err(|_| RunError::Stopped)?;
            self.available_sender(sender.as_ref())?.try_send(work)
        };
        result.map_err(|error| match error {
            mpsc::error::TrySendError::Closed(_) => RunError::Stopped,
            mpsc::error::TrySendError::Full(_) => RunError::Full,
        })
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
    sources: Sources,
    log: Log,
) -> io::Result<Writer<A>> {
    let (sender, queue) = mpsc::channel(queue_size);
    let (finished, done) = oneshot::channel();
    let started = Arc::new(AtomicBool::new(false));
    let ready = Arc::clone(&started);
    let thread = thread::Builder::new()
        .name("app-writer".into())
        .spawn(move || {
            log.route_panics();
            let result = catch_unwind(AssertUnwindSafe(|| {
                run(start, &ready, queue, sources, &log)
            }))
            .unwrap_or(Err(ServeError::WriterStopped));
            if result.is_err() {
                log.write(format_args!("application writer stopped"));
            }
            let _ = finished.send(result);
        })?;
    let handle = WriterHandle(Arc::new(Queue {
        sender: Mutex::new(Some(sender)),
        started,
        thread: thread.thread().id(),
    }));
    Ok(Writer {
        handle,
        done,
        thread,
    })
}

fn run<A: Served>(
    start: impl FnOnce(u64, u64, Entropy) -> Result<A, Fault>,
    ready: &AtomicBool,
    mut queue: mpsc::Receiver<Work<A>>,
    mut sources: Sources,
    log: &Log,
) -> Result<(), ServeError> {
    let (now, seed) = sources.next()?;
    let mut app = start(now, seed, |bytes| {
        getrandom::fill(bytes).map_err(|_| EntropyUnavailable)
    })
    .map_err(|fault| ServeError::Startup(fault.to_string()))?;
    after(&mut app, &mut sources, |message| log.write(message))?;
    ready.store(true, Ordering::Release);
    while let Some(work) = queue.blocking_recv() {
        match work {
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
                let _ = work.reply.send(Some(Finished { reply, now }));
            }
            Work::Local(work) => {
                let (now, seed) = sources.next()?;
                work(&mut app, now, seed);
            }
        }
        after(&mut app, &mut sources, |message| log.write(message))?;
    }
    Ok(())
}

fn after<A: Served>(
    app: &mut A,
    sources: &mut Sources,
    mut log: impl FnMut(fmt::Arguments<'_>),
) -> Result<(), ServeError> {
    if let Some(fault) = app.stopped() {
        log(format_args!("{fault}"));
        return Err(ServeError::WriterStopped);
    }
    let mut error = Ok(());
    let outcomes = app.run_after_with(|| match sources.next() {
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
        } = outcome
        {
            log(format_args!(
                "after reaction={reaction:?} trace={} now={now} seed={seed}",
                trace.0,
            ));
        }
    }
    if let Some(fault) = app.stopped() {
        log(format_args!("{fault}"));
        return Err(ServeError::WriterStopped);
    }
    error
}

#[cfg(test)]
mod tests;
