mod batch;
mod readers;
mod release;

use std::{
    cell::Cell,
    fmt, io,
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    sync::{
        Arc, Mutex, OnceLock, RwLock, RwLockReadGuard, RwLockWriteGuard,
        atomic::{AtomicBool, Ordering},
        mpsc::channel,
    },
    thread,
};

use engine::{
    Code, CommitMode, EntropyUnavailable, Fault, Reply, Request, RequestReply, Served,
    application::{AfterOutcome, RequestKey},
    wire::Value,
};
use tokio::{
    sync::{mpsc, oneshot},
    time::{self, Instant},
};

use crate::{ServeError, Wake, log::Log};
use batch::Batch;
pub(crate) use batch::Limits;
use release::{Answer, Release};

pub(crate) type Entropy = fn(&mut [u8]) -> Result<(), EntropyUnavailable>;

type LocalWrite<A> = Box<dyn FnOnce(&mut A, u64, u64) -> Answer + Send>;
type LocalRead<A> = Box<dyn FnOnce(&A, u64, u64) -> Answer + Send>;

enum Work<A: 'static> {
    Request(RequestWork<A>),
    Local(LocalWrite<A>),
    Shared(LocalRead<A>),
    Maintain,
}

struct RequestWork<A: 'static> {
    pub request: &'static Request<A>,
    pub input: Value,
    key: Option<KeyInput>,
    pub reply: oneshot::Sender<Option<Finished>>,
    pub delivery: Delivery,
    pub progress: Arc<Progress>,
}

#[derive(Clone, Copy)]
enum Delivery {
    Http(Instant),
    Driver(DriverDelivery),
}

#[derive(Clone, Copy)]
pub(crate) enum DriverDelivery {
    Work,
    Report,
}

#[derive(Default)]
struct Progress {
    claimed: AtomicBool,
    commit: OnceLock<u64>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum DispatchError {
    Admission(RunError),
    DurableCommit,
    UnknownCommit,
}

pub(crate) struct KeyInput {
    pub text: String,
    pub retention: u64,
    pub session_field: Option<&'static str>,
    pub missing_session: bool,
}

pub(crate) struct Finished {
    pub reply: RequestReply,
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

    fn now(&mut self) -> u64 {
        self.now = self.now.max((self.clock)());
        self.now
    }

    fn next(&mut self) -> Result<(u64, u64), ServeError> {
        Ok((self.now(), (self.seed)()?))
    }
}

/// Failure to admit or complete in-process work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunError {
    Unavailable,
    Full,
    Stopped,
    Reentrant,
    Unregistered,
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "Writer is starting or shutting down",
            Self::Full => "Writer queue is full",
            Self::Stopped => "Writer stopped",
            Self::Unregistered => "Request is not registered for this driver",
            Self::Reentrant => "App threads cannot wait on the writer",
        })
    }
}

impl std::error::Error for RunError {}

impl From<RunError> for io::Error {
    fn from(error: RunError) -> Self {
        Self::other(error)
    }
}

struct Senders<A: 'static> {
    writes: mpsc::Sender<Work<A>>,
    reads: mpsc::Sender<RequestWork<A>>,
}

struct Queue<A: 'static> {
    senders: Mutex<Option<Senders<A>>>,
    started: AtomicBool,
    has_journal: AtomicBool,
    release: Release,
    sources: Mutex<Sources>,
}

impl<A> Queue<A> {
    fn close(&self) {
        self.release.stop();
        if let Ok(mut senders) = self.senders.lock() {
            senders.take();
        }
    }

    fn submit<T>(
        &self,
        work: T,
        queue: impl FnOnce(&Senders<A>) -> &mpsc::Sender<T>,
    ) -> Result<(), RunError> {
        self.with_senders(|senders| {
            queue(senders).try_send(work).map_err(|error| match error {
                mpsc::error::TrySendError::Closed(_) => RunError::Stopped,
                mpsc::error::TrySendError::Full(_) => RunError::Full,
            })
        })
    }

    fn with_senders<T>(
        &self,
        use_senders: impl FnOnce(&Senders<A>) -> Result<T, RunError>,
    ) -> Result<T, RunError> {
        let senders = self.senders.lock().map_err(|_| RunError::Stopped)?;
        let senders = senders.as_ref().ok_or(RunError::Unavailable)?;
        if senders.writes.is_closed() || senders.reads.is_closed() {
            return Err(RunError::Stopped);
        }
        if !self.started.load(Ordering::Acquire) {
            return Err(RunError::Unavailable);
        }
        use_senders(senders)
    }
}

/// A shared handle to the app writer.
pub struct WriterHandle<A: 'static>(Arc<Handles<A>>);

thread_local! {
    static APP_THREAD: Cell<bool> = const { Cell::new(false) };
}

struct Handles<A: 'static>(Arc<Queue<A>>);

impl<A> std::ops::Deref for Handles<A> {
    type Target = Queue<A>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<A> Drop for Handles<A> {
    fn drop(&mut self) {
        self.0.close();
    }
}

impl<A> Clone for WriterHandle<A> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<A> WriterHandle<A> {
    pub(crate) fn maintain(&self) {
        if self.0.has_journal.load(Ordering::Relaxed) {
            let _ = self.0.submit(Work::Maintain, |senders| &senders.writes);
        }
    }

    /// Runs in-process work with the writer's flow time and seed.
    pub fn run<R: Send + 'static>(
        &self,
        work: impl FnOnce(&mut A, u64, u64) -> R + Send + 'static,
    ) -> Result<R, RunError> {
        self.local(|reply| {
            Work::Local(Box::new(move |app, now, seed| {
                let value = work(app, now, seed);
                Box::new(move || {
                    let _ = reply.send(value);
                })
            }))
        })
    }

    /// Runs shared work on the writer at a durability barrier.
    pub fn run_shared<R: Send + 'static>(
        &self,
        work: impl FnOnce(&A, u64, u64) -> R + Send + 'static,
    ) -> Result<R, RunError> {
        self.local(|reply| {
            Work::Shared(Box::new(move |app, now, seed| {
                let value = work(app, now, seed);
                Box::new(move || {
                    let _ = reply.send(value);
                })
            }))
        })
    }

    fn local<R>(
        &self,
        work: impl FnOnce(std::sync::mpsc::Sender<R>) -> Work<A>,
    ) -> Result<R, RunError> {
        if APP_THREAD.with(Cell::get) {
            return Err(RunError::Reentrant);
        }
        let (reply, receive) = channel();
        self.0.submit(work(reply), |senders| &senders.writes)?;
        receive.recv().map_err(|_| RunError::Stopped)
    }

    #[cfg(test)]
    pub(crate) fn started(&self) -> bool {
        self.0.started.load(Ordering::Acquire)
    }

    pub(crate) fn close(&self) {
        self.0.close();
    }

    pub(crate) fn available(&self) -> Result<(), RunError> {
        self.0.with_senders(|_| Ok(()))
    }

    pub(crate) fn driver_store(&self) -> Option<[u8; 16]> {
        self.0.release.store_id()
    }

    pub(crate) fn drivers_stopping(&self) -> bool {
        self.0.release.stopping()
    }

    pub(crate) fn stop_drivers(&self) {
        self.0.release.stop();
    }

    pub(crate) fn durable_sequence(&self) -> u64 {
        self.0.release.durable()
    }

    pub(crate) fn wait_past(
        &self,
        watcher: usize,
        sequence: u64,
        deadline: Option<u64>,
        ready: &mut dyn FnMut() -> bool,
    ) -> Wake {
        self.0.release.wait_past(
            watcher,
            sequence,
            deadline,
            || self.driver_now().ok(),
            ready,
        )
    }

    pub(crate) fn notify_driver(&self, watcher: usize) {
        self.0.release.notify(watcher);
    }

    pub(crate) fn driver_now(&self) -> Result<u64, RunError> {
        Ok(self.0.sources.lock().map_err(|_| RunError::Stopped)?.now())
    }

    pub(crate) fn deliver(
        &self,
        request: &'static Request<A>,
        input: Value,
        delivery: DriverDelivery,
    ) -> Result<Reply<Value, Code>, RunError> {
        if APP_THREAD.with(Cell::get) {
            return Err(RunError::Reentrant);
        }
        let (reply, receive) = oneshot::channel();
        let work = RequestWork {
            request,
            input,
            reply,
            key: None,
            delivery: Delivery::Driver(delivery),
            progress: Arc::new(Progress::default()),
        };
        let send = if request.reader().is_some() {
            let queue = self.0.with_senders(|senders| Ok(senders.reads.clone()))?;
            queue.blocking_send(work).map_err(|_| RunError::Stopped)
        } else {
            let queue = self.0.with_senders(|senders| Ok(senders.writes.clone()))?;
            queue
                .blocking_send(Work::Request(work))
                .map_err(|_| RunError::Stopped)
        };
        send?;
        receive
            .blocking_recv()
            .map_err(|_| RunError::Stopped)?
            .and_then(|finished| match finished.reply {
                RequestReply::Fresh(reply) => Some(reply),
                RequestReply::Replayed(_) => None,
            })
            .ok_or(RunError::Unavailable)
    }

    pub(crate) async fn dispatch(
        &self,
        request: &'static Request<A>,
        input: Value,
        key: Option<KeyInput>,
        deadline: Instant,
    ) -> Result<Finished, DispatchError> {
        let (reply, receive) = oneshot::channel();
        let progress = Arc::new(Progress::default());
        let work = RequestWork {
            request,
            input,
            reply,
            key,
            delivery: Delivery::Http(deadline),
            progress: Arc::clone(&progress),
        };
        if request.reader().is_some() {
            self.0.submit(work, |senders| &senders.reads)
        } else {
            self.0
                .submit(Work::Request(work), |senders| &senders.writes)
        }
        .map_err(DispatchError::Admission)?;
        wait_for_reply(receive, &progress.claimed, deadline)
            .await
            .map_err(|error| match (error, progress.commit.get()) {
                (RunError::Stopped, Some(&sequence)) if sequence <= self.0.release.durable() => {
                    DispatchError::DurableCommit
                }
                (RunError::Stopped, Some(_)) => DispatchError::UnknownCommit,
                _ => DispatchError::Admission(error),
            })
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
    reader_threads: usize,
    limits: Limits,
    sources: Sources,
    log: Log,
    watches: Vec<&'static [&'static str]>,
) -> io::Result<Writer<A>> {
    let (writes, queue) = mpsc::channel(queue_size);
    let (reads, read_queue) = mpsc::channel(queue_size);
    let (finished, done) = oneshot::channel();
    let handle = Arc::new(Queue {
        senders: Mutex::new(Some(Senders { writes, reads })),
        started: AtomicBool::new(false),
        has_journal: AtomicBool::new(false),
        release: Release::new(watches),
        sources: Mutex::new(sources),
    });
    let admission = Arc::clone(&handle);
    let thread = thread::Builder::new()
        .name("app-writer".into())
        .spawn(move || {
            APP_THREAD.set(true);
            log.route_panics();
            let result = catch_unwind(AssertUnwindSafe(|| {
                let sources = || {
                    admission
                        .sources
                        .lock()
                        .map_err(|_| ServeError::WriterStopped)
                };
                let (now, seed) = sources()?.next()?;
                let mut app = start(now, seed, |bytes| {
                    getrandom::fill(bytes).map_err(|_| EntropyUnavailable)
                })
                .map_err(|fault| ServeError::Startup(fault.to_string()))?;
                app.set_commit_mode(CommitMode::Grouped);
                app.watch_concepts(&admission.release.concepts());
                let journal_id = app.store_id();
                admission
                    .has_journal
                    .store(journal_id.is_some(), Ordering::Relaxed);
                let store_id = match journal_id {
                    Some(id) => id,
                    None => {
                        let mut id = [0; 16];
                        getrandom::fill(&mut id).map_err(io::Error::other)?;
                        id
                    }
                };
                {
                    let mut sources = sources()?;
                    sources.now = sources.now.max(app.committed_now());
                }
                let workers = Workers {
                    app: RwLock::new(app),
                    turnstile: Mutex::new(()),
                    release: &admission.release,
                    log: &log,
                    admission: &admission,
                };
                workers
                    .release
                    .advance(workers.read()?.sequences().durable, &[]);
                readers::with_pool(&workers, reader_threads, read_queue, || {
                    workers.run(queue, limits, store_id)
                })
            }))
            .unwrap_or(Err(ServeError::WriterStopped));
            if result.is_err() {
                admission.close();
                log.write(format_args!("application writer stopped"));
            }
            let _ = finished.send(result);
        })?;
    let handle = WriterHandle(Arc::new(Handles(handle)));
    Ok(Writer {
        handle,
        done,
        thread,
    })
}

struct Workers<'a, A: 'static> {
    app: RwLock<A>,
    turnstile: Mutex<()>,
    release: &'a Release,
    log: &'a Log,
    admission: &'a Queue<A>,
}

impl<A: Served> Workers<'_, A> {
    fn read(&self) -> Result<RwLockReadGuard<'_, A>, ServeError> {
        self.app.read().map_err(|_| ServeError::WriterStopped)
    }

    fn read_request(&self) -> Result<RwLockReadGuard<'_, A>, ServeError> {
        drop(
            self.turnstile
                .lock()
                .map_err(|_| ServeError::WriterStopped)?,
        );
        self.read()
    }

    fn write(&self) -> Result<RwLockWriteGuard<'_, A>, ServeError> {
        // RwLock admission policy is platform-specific. Close the turnstile while the writer waits.
        let _turn = self
            .turnstile
            .lock()
            .map_err(|_| ServeError::WriterStopped)?;
        self.app.write().map_err(|_| ServeError::WriterStopped)
    }

    fn now(&self, floor: u64) -> Result<u64, ServeError> {
        let mut sources = self
            .admission
            .sources
            .lock()
            .map_err(|_| ServeError::WriterStopped)?;
        sources.now = sources.now.max(floor);
        Ok(sources.now())
    }

    fn next(&self, floor: u64) -> Result<(u64, u64), ServeError> {
        let mut sources = self
            .admission
            .sources
            .lock()
            .map_err(|_| ServeError::WriterStopped)?;
        sources.now = sources.now.max(floor);
        sources.next()
    }

    fn sync(&self, batch: &mut Batch<'_>, writes_waiting: bool) -> Result<(), ServeError> {
        let app = self.read()?;
        batch.check(
            app.sequences(),
            app.concept_changes(),
            writes_waiting,
            || app.sync(),
        )?;
        let sequences = app.sequences();
        if sequences.durable == sequences.committed {
            self.maintain(&*app, app.committed_now())?;
        }
        Ok(())
    }

    fn maintain(&self, app: &A, now: u64) -> Result<(), ServeError> {
        if let Err(fault) = app.maintain_journal(now) {
            self.log.write(format_args!("{fault}"));
            self.release.fail();
            return Err(ServeError::WriterStopped);
        }
        Ok(())
    }

    fn run(
        &self,
        mut queue: mpsc::Receiver<Work<A>>,
        limits: Limits,
        store_id: [u8; 16],
    ) -> Result<(), ServeError> {
        let mut batch = Batch::new(limits, self.release, self.log);
        check_stopped(&*self.read()?, |message| self.log.write(message))?;
        self.drain(&mut batch)?;
        self.sync(&mut batch, false)?;
        self.admission.started.store(true, Ordering::Release);
        self.release.start(store_id);
        loop {
            let work = match queue.try_recv() {
                Ok(work) => {
                    self.sync(&mut batch, true)?;
                    work
                }
                Err(_) => {
                    self.sync(&mut batch, false)?;
                    let Some(work) = queue.blocking_recv() else {
                        break;
                    };
                    work
                }
            };
            if self.release.failed() {
                return Err(ServeError::WriterStopped);
            }
            let (answer, barrier, replayed) = match work {
                Work::Request(work) => {
                    if !work.ready(self.release) {
                        let _ = work.reply.send(None);
                        continue;
                    }
                    let mut app = self.write()?;
                    if !work.claim(self.release) {
                        let _ = work.reply.send(None);
                        continue;
                    }
                    let (now, seed) = self.next(app.committed_now())?;
                    let before = app.sequences();
                    let reply = catch_unwind(AssertUnwindSafe(|| {
                        if let Some(key) = &work.key {
                            match RequestKey::parse(
                                &key.text,
                                now,
                                key.retention,
                                key.session_field,
                                key.missing_session,
                            ) {
                                Ok(key) => {
                                    work.request
                                        .run_keyed(&mut app, (now, seed), &work.input, key)
                                }
                                Err(code) => RequestReply::Fresh(Reply::Failed(code)),
                            }
                        } else {
                            RequestReply::Fresh(work.request.run(&mut app, now, seed, &work.input))
                        }
                    }));
                    let sequences = app.sequences();
                    if sequences.committed > before.committed
                        || matches!(
                            reply,
                            Ok(
                                RequestReply::Fresh(Reply::Answered(_) | Reply::CommittedError(_))
                                    | RequestReply::Replayed(_)
                            )
                        )
                    {
                        let _ = work.progress.commit.set(sequences.committed);
                    }
                    if sequences.durable > before.durable {
                        self.release
                            .advance(sequences.durable, app.concept_changes());
                    }
                    let reply = reply.unwrap_or_else(|panic| resume_unwind(panic));
                    check_stopped(&*app, |message| self.log.write(message))?;
                    drop(app);
                    let replayed = matches!(reply, RequestReply::Replayed(_));
                    (work.answer(reply, now, seed, self.log), false, replayed)
                }
                Work::Local(work) => {
                    self.sync(&mut batch, false)?;
                    let mut app = self.write()?;
                    let (now, seed) = self.next(app.committed_now())?;
                    let answer = work(&mut app, now, seed);
                    check_stopped(&*app, |message| self.log.write(message))?;
                    (answer, true, false)
                }
                Work::Maintain => {
                    let app = self.read()?;
                    let sequences = app.sequences();
                    if sequences.durable == sequences.committed {
                        self.maintain(&*app, self.now(app.committed_now())?)?;
                    }
                    continue;
                }
                Work::Shared(work) => {
                    self.sync(&mut batch, false)?;
                    let app = self.read()?;
                    let (now, seed) = self.next(app.committed_now())?;
                    let answer = work(&app, now, seed);
                    check_stopped(&*app, |message| self.log.write(message))?;
                    (answer, false, false)
                }
            };
            if !replayed {
                self.drain(&mut batch)?;
            }
            let watermark = self.read()?.sequences().committed;
            self.release.register(watermark, answer);
            self.sync(&mut batch, !barrier && !queue.is_empty())?;
        }
        if let Err(fault) = self.read()?.finish_journal() {
            self.log.write(format_args!("{fault}"));
            return Err(ServeError::WriterStopped);
        }
        Ok(())
    }

    fn drain(&self, batch: &mut Batch<'_>) -> Result<(), ServeError> {
        let mut more = self.read()?.has_pending_after();
        if !more {
            return Ok(());
        }
        while more {
            self.sync(batch, true)?;
            more = false;
            let mut error = Ok(());
            let mut supplied = false;
            let outcomes = {
                let mut app = self.write()?;
                app.run_after_with(|store| {
                    if std::mem::replace(&mut supplied, true) {
                        more = true;
                        return None;
                    }
                    match self.next(store.committed_now()) {
                        Ok(input) => Some(input),
                        Err(failure) => {
                            error = Err(failure);
                            None
                        }
                    }
                })
            };
            error?;
            for outcome in outcomes {
                if let AfterOutcome::Blocked {
                    reaction,
                    run,
                    fault,
                } = outcome
                {
                    return Err(ServeError::AfterBlocked {
                        reaction,
                        run,
                        fault: Box::new(fault),
                    });
                }
                log_after(outcome, |message| self.log.write(message));
            }
            check_stopped(&*self.read()?, |message| self.log.write(message))?;
        }
        if self.read()?.has_pending_after() {
            self.log
                .write(format_args!("pending after runs could not be drained"));
            return Err(ServeError::WriterStopped);
        }
        Ok(())
    }
}

impl<A> RequestWork<A> {
    fn ready(&self, release: &Release) -> bool {
        !self.reply.is_closed()
            && match self.delivery {
                Delivery::Http(deadline) => Instant::now() < deadline,
                Delivery::Driver(DriverDelivery::Work) => !release.stopping(),
                Delivery::Driver(DriverDelivery::Report) => true,
            }
    }

    fn claim(&self, release: &Release) -> bool {
        self.ready(release) && !self.progress.claimed.swap(true, Ordering::AcqRel)
    }

    fn answer(self, reply: RequestReply, now: u64, seed: u64, log: &Log) -> Answer {
        if let RequestReply::Fresh(Reply::Faulted(trace)) = reply {
            if matches!(self.delivery, Delivery::Driver(_)) {
                log.write(format_args!(
                    "driver request address={:?} trace={} now={now} seed={seed}",
                    self.request.address, trace.0,
                ));
            } else {
                log.write(format_args!(
                    "application fault trace={} request={:?} now={now} seed={seed}",
                    trace.0, self.request.name,
                ));
            }
        }
        Box::new(move || {
            let _ = self.reply.send(Some(Finished { reply, now }));
        })
    }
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

fn log_after(outcome: AfterOutcome, mut log: impl FnMut(fmt::Arguments<'_>)) {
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

#[cfg(test)]
mod tests;

#[cfg(test)]
mod group_tests;

#[cfg(test)]
mod time_tests;
