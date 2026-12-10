use std::{
    fs,
    io::{self, Write},
    path::Path,
    sync::{
        Arc, Condvar, Mutex, PoisonError, TryLockError,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use engine::{
    TraceId,
    persistence::{JournalError, LoadError, LoadedState, SchemaDescription, Snapshot},
};

use super::{
    Boundary, FileLayer, catalog,
    codec::{self, Kind, StoreId},
    files::Publication,
    frame, header, io_error, path,
    recovery::{self, Scan},
};

const DAY_MILLIS: u64 = 24 * 60 * 60 * 1_000;

pub(super) type Rebuild = Box<dyn Fn(LoadedState) -> Result<Snapshot, LoadError> + Send>;

pub(super) struct Target {
    pub sequence: u64,
    pub id: StoreId,
    pub trace: TraceId,
    pub now: u64,
    pub schema: SchemaDescription,
}

#[derive(Default)]
struct Inbox {
    mailbox: Mutex<Mailbox>,
    wake: Condvar,
    durable: AtomicU64,
}

#[derive(Default)]
struct Mailbox {
    pending: Option<Build>,
    status: Status,
    closing: bool,
}

#[derive(Default)]
enum Status {
    #[default]
    Ready,
    Repair,
    Fatal(LoadError),
    EncodingFailed,
}

struct Build {
    target: Target,
    rollover: Duration,
    request: Request,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Request {
    Automatic,
    Explicit,
}

pub(super) struct Schedule {
    inbox: Arc<Inbox>,
    worker: Option<JoinHandle<()>>,
    queued: Option<Build>,
    last_closed: u64,
    limit: u64,
    repair: bool,
}

impl Schedule {
    pub fn start(
        directory: &Path,
        layer: impl FileLayer + Send + 'static,
        limit: u64,
        rebuild: Rebuild,
    ) -> Result<Self, JournalError> {
        let inbox = Arc::new(Inbox::default());
        let worker_inbox = Arc::clone(&inbox);
        let data = directory.to_path_buf();
        let worker = thread::Builder::new()
            .name("checkpointer".into())
            .spawn(move || {
                let files = Publication {
                    layer: &layer,
                    directory: &data,
                };
                while let Some(Build { target, rollover, .. }) = worker_inbox.next() {
                    let started = Instant::now();
                    match build(&files, &target, &*rebuild) {
                        Ok(Published::Saved) => {
                            let durable = worker_inbox.durable.load(Relaxed);
                            report(format_args!(
                                "snapshot saved at sequence {}, build {:.3} ms, rollover {:.3} ms, lag {} sequences",
                                target.sequence, started.elapsed().as_secs_f64() * 1_000.0,
                                rollover.as_secs_f64() * 1_000.0, durable.saturating_sub(target.sequence),
                            ));
                        }
                        Ok(Published::Skipped) => {}
                        Err(status) => {
                            let mut mailbox = worker_inbox.mailbox.lock().unwrap_or_else(PoisonError::into_inner);
                            mailbox.status = status;
                            if !matches!(mailbox.status, Status::EncodingFailed)
                                || mailbox.pending.as_ref().is_some_and(|build| build.request == Request::Automatic)
                            {
                                mailbox.pending = None;
                            }
                        }
                    }
                }
            })
            .map_err(|error| io_error(directory, "start checkpointer for", error))?;
        Ok(Self {
            inbox,
            worker: Some(worker),
            queued: None,
            last_closed: 0,
            limit,
            repair: false,
        })
    }

    pub fn due(&self, growth: engine::persistence::LogGrowth, now: u64) -> bool {
        growth.bytes >= self.limit || now.saturating_sub(growth.since) >= DAY_MILLIS
    }

    pub fn repairing(&self) -> bool {
        self.repair
    }

    pub fn check(&mut self, durable: u64) -> Result<bool, LoadError> {
        self.inbox.durable.store(durable, Relaxed);
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.is_finished())
        {
            return Err(LoadError::Journal(JournalError::Unavailable));
        }
        let mut mailbox = match self.inbox.mailbox.try_lock() {
            Ok(mailbox) => mailbox,
            Err(TryLockError::Poisoned(error)) => error.into_inner(),
            Err(TryLockError::WouldBlock) => return Ok(self.repairing()),
        };
        let repair = mailbox.deliver(&mut self.queued, &mut self.repair)?;
        if mailbox.pending.is_some() {
            self.inbox.wake.notify_one();
        }
        Ok(repair)
    }

    #[cfg(test)]
    pub fn encoding_suspended(&self) -> bool {
        let mailbox = self.inbox.mailbox.lock().unwrap();
        matches!(mailbox.status, Status::EncodingFailed) && mailbox.pending.is_none()
    }

    pub fn submitted(&self, sequence: u64) -> bool {
        sequence <= self.last_closed
    }

    pub fn submit(&mut self, target: Target, rollover: Duration, mut request: Request) {
        if request == Request::Automatic {
            if self.submitted(target.sequence) {
                return;
            }
            if let Some(queued) = &self.queued {
                request = queued.request;
            }
        }
        self.last_closed = target.sequence;
        self.queued = Some(Build {
            target,
            rollover,
            request,
        });
    }

    pub fn repaired(&mut self, current: Boundary) {
        self.last_closed = current.sequence;
        self.queued = None;
        self.repair = false;
    }

    pub fn finish(&mut self) -> Result<bool, LoadError> {
        self.close(true)?;
        let mut mailbox = self
            .inbox
            .mailbox
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        mailbox.deliver(&mut self.queued, &mut self.repair)
    }

    fn close(&mut self, finish: bool) -> Result<(), LoadError> {
        let Some(worker) = self.worker.take() else {
            return Ok(());
        };
        {
            let mut mailbox = self
                .inbox
                .mailbox
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if finish {
                // Inspect the outcome after joining, including results recorded during shutdown.
                let _ = mailbox.deliver(&mut self.queued, &mut self.repair);
            } else {
                mailbox.pending = None;
            }
            mailbox.closing = true;
            self.inbox.wake.notify_one();
        }
        worker
            .join()
            .map_err(|_| LoadError::Journal(JournalError::Unavailable))
    }
}

impl Drop for Schedule {
    fn drop(&mut self) {
        let _ = self.close(false);
    }
}

impl Mailbox {
    fn deliver(
        &mut self,
        queued: &mut Option<Build>,
        repair: &mut bool,
    ) -> Result<bool, LoadError> {
        match &self.status {
            Status::Repair => {
                *repair = true;
                self.status = Status::Ready;
            }
            Status::Fatal(error) => return Err(error.clone()),
            Status::Ready | Status::EncodingFailed => {}
        }
        if *repair {
            *queued = None;
            return Ok(true);
        }
        if let Some(mut build) = queued.take() {
            if self
                .pending
                .as_ref()
                .is_some_and(|pending| pending.request == Request::Explicit)
            {
                build.request = Request::Explicit;
            }
            if build.request == Request::Explicit || matches!(self.status, Status::Ready) {
                self.pending = Some(build);
            }
        }
        Ok(false)
    }
}

impl Inbox {
    fn next(&self) -> Option<Build> {
        let mut mailbox = self
            .wake
            .wait_while(
                self.mailbox.lock().unwrap_or_else(PoisonError::into_inner),
                |mailbox| !mailbox.closing && mailbox.pending.is_none(),
            )
            .unwrap_or_else(PoisonError::into_inner);
        let build = mailbox.pending.take()?;
        mailbox.status = Status::Ready;
        Some(build)
    }
}

enum Published {
    Saved,
    Skipped,
}

fn build(
    files: &Publication<'_>,
    target: &Target,
    rebuild: &dyn Fn(LoadedState) -> Result<Snapshot, LoadError>,
) -> Result<Published, Status> {
    let until = target.sequence;
    let history = match catalog(files.directory)
        .map_err(LoadError::Journal)
        .and_then(|catalog| recovery::scan(files.directory, &catalog, Scan::Closed { until }))
    {
        Ok(history) => history,
        Err(error @ LoadError::Journal(JournalError::Io { .. } | JournalError::Corrupt { .. })) => {
            report(format_args!(
                "Snapshot replay failed: {error}; repairing from live state"
            ));
            return Err(Status::Repair);
        }
        Err(error) => return Err(Status::Fatal(error)),
    };
    let previous = history.retained;
    let growth = history.log_growth;
    if history.last != until {
        report(format_args!(
            "Snapshot replay ended at sequence {}, expected {until}; repairing from live state",
            history.last
        ));
        return Err(Status::Repair);
    }
    if history.id != Some(target.id)
        || history.schema() != Some(&target.schema)
        || history.last_trace != Some(target.trace)
        || history.committed_now != target.now
    {
        return Err(Status::Fatal(LoadError::State {
            block: "store".into(),
            detail: format!(
                "Snapshot replay metadata differs from the live state at sequence {until}"
            ),
        }));
    }
    if previous.is_some_and(|boundary| boundary.sequence == until) {
        return Ok(Published::Skipped);
    }
    let snapshot = match history
        .into_state()
        .and_then(|loaded| rebuild(loaded.ok_or(LoadError::Journal(JournalError::Unavailable))?))
    {
        Ok(snapshot) => snapshot,
        Err(error) => return Err(Status::Fatal(error)),
    };
    match save(files, target, &snapshot) {
        Ok(()) => {}
        Err(JournalError::Encoding) => {
            let last = previous.map_or(0, |boundary| boundary.sequence);
            let log_start = previous.map_or(1, |boundary| boundary.log_start);
            let bytes = retained_log_bytes(files.directory, log_start)
                .unwrap_or_else(|| growth.map_or(0, |growth| growth.bytes));
            report(format_args!(
                "Cannot encode snapshot at sequence {until}; automatic snapshots suspended. Last checkpoint sequence {last}, at least {bytes} log bytes retained"
            ));
            return Err(Status::EncodingFailed);
        }
        Err(error) => {
            report(format_args!("Snapshot at sequence {until} failed: {error}"));
            return Ok(Published::Skipped);
        }
    }
    if let Err(error) = files.prune(until, previous, previous.map(|boundary| boundary.log_start)) {
        report(format_args!(
            "Snapshot retention at sequence {until} failed: {error}"
        ));
    }
    Ok(Published::Saved)
}

fn retained_log_bytes(directory: &Path, log_start: u64) -> Option<u64> {
    catalog(directory)
        .ok()?
        .logs
        .iter()
        .filter(|file| file.sequence >= log_start)
        .try_fold(0_u64, |bytes, file| {
            Some(bytes.saturating_add(fs::metadata(&file.path).ok()?.len()))
        })
}

pub(super) fn save(
    files: &Publication<'_>,
    target: &Target,
    snapshot: &Snapshot,
) -> Result<(), JournalError> {
    let sequence = target.sequence;
    let payload = engine::wire::json::encode_exact_limited(
        &codec::snapshot_value(snapshot, target.trace, target.now),
        u32::MAX as usize,
    )
    .ok_or(JournalError::Encoding)?;
    let data = frame::encode(sequence, sequence, &payload)?;
    let header = header(target.id, Kind::Snapshot, &target.schema, sequence)?;
    let snapshot = files.stage(Kind::Snapshot, &header, &data)?;
    files.publish(
        Kind::Snapshot,
        &snapshot,
        &path(files.directory, Kind::Snapshot, sequence),
    )
}

pub(super) fn report(message: std::fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr().lock(), "{message}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_busy_mailbox_leaves_the_newest_target_with_the_writer() {
        let inbox = Arc::new(Inbox::default());
        let mut schedule = Schedule {
            inbox: Arc::clone(&inbox),
            worker: None,
            queued: None,
            last_closed: 0,
            limit: 1,
            repair: false,
        };
        let mailbox = inbox.mailbox.lock().unwrap();
        for sequence in 1..=3 {
            schedule.submit(
                Target {
                    sequence,
                    id: [0; 16],
                    trace: TraceId(sequence),
                    now: sequence,
                    schema: SchemaDescription::default(),
                },
                Duration::ZERO,
                Request::Automatic,
            );
            assert!(!schedule.check(sequence).unwrap());
        }
        assert!(mailbox.pending.is_none());
        drop(mailbox);
        assert!(!schedule.check(3).unwrap());
        let mailbox = inbox.mailbox.lock().unwrap();
        assert_eq!(mailbox.pending.as_ref().unwrap().target.sequence, 3);
    }
}
