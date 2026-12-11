#[path = "drivers/checkpoints.rs"]
mod checkpoints;
#[path = "drivers/exposure.rs"]
mod exposure;
#[path = "drivers/mail.rs"]
mod mail;
#[path = "drivers/timing.rs"]
mod timing;

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering::Relaxed},
    mpsc,
};

use engine::persistence::{
    Change, ChangeSet, Journal, JournalError, LoadError, LoadedState, SchemaDescription, Snapshot,
};
use tasks::{
    authenticating::values::{Password, Username},
    drivers as tasks_drivers,
    generated::{App, TaskingTaskId},
    tasking::values::Title,
};
use transport_http::{Driver, DriverContext, ServeError, Settings, Wake, WriterHandle, serve};

use super::*;

const NOW: u64 = 10;

pub(super) struct Harness {
    pub(super) writer: WriterHandle<App>,
    pub(super) context: DriverContext<App>,
    pub(super) addr: SocketAddr,
    pub(super) clock: Arc<AtomicU64>,
    stop: tokio::sync::oneshot::Sender<()>,
    thread: thread::JoinHandle<Result<(), ServeError>>,
}

impl Harness {
    pub(super) fn open(journal: Option<Box<dyn Journal>>, now: u64) -> Self {
        let (context_tx, context_rx) = mpsc::sync_channel(1);
        let (bound_tx, bound_rx) = mpsc::sync_channel(1);
        let (stop, stopping) = tokio::sync::oneshot::channel();
        let clock = Arc::new(AtomicU64::new(now));
        let tick = Arc::clone(&clock);
        let addresses = tasks_drivers::addresses();
        let thread = thread::spawn(move || {
            serve(
                move |now, _, _| start(journal, now),
                tasks::http(),
                Settings {
                    bind: ([127, 0, 0, 1], 0).into(),
                    clock: Box::new(move || tick.load(Relaxed)),
                    on_listening: Box::new(move |addr, writer| {
                        bound_tx.send((addr, writer)).unwrap()
                    }),
                    drivers: vec![Driver::new(
                        addresses,
                        &["Mailing", "Timing"],
                        move |context| {
                            context_tx.send(context).unwrap();
                        },
                    )],
                    ..Settings::default()
                },
                async {
                    let _ = stopping.await;
                },
            )
        });
        let (addr, writer) = bound_rx.recv_timeout(TEST_DEADLINE).unwrap();
        let context = context_rx.recv_timeout(TEST_DEADLINE).unwrap();
        Self {
            writer,
            context,
            addr,
            clock,
            stop,
            thread,
        }
    }

    pub(super) fn finish(self) -> Result<(), ServeError> {
        let _ = self.stop.send(());
        self.thread.join().unwrap()
    }
}

pub(super) fn start(journal: Option<Box<dyn Journal>>, now: u64) -> Result<App, engine::Fault> {
    let mut draw = 0;
    tasks::start_with_journal(
        now,
        0,
        move |bytes| {
            draw += 1;
            bytes.fill(draw);
            Ok(())
        },
        journal,
    )
}

fn seed(app: &mut App) -> TaskingTaskId {
    app.without_reactions(NOW, 0, |direct| {
        direct
            .authenticating
            .register(Username(USERNAME.into()), Password(PASSWORD.into()))?;
        direct
            .tasking
            .add(Title("A task".into()), engine::Time(100))
    })
    .unwrap()
}

fn file(path: &Path, mode: OpenMode) -> Box<dyn Journal> {
    persistence::open(path, mode).unwrap()
}

type RejectCommit = Box<dyn FnMut(&ChangeSet) -> bool + Send>;

struct ObservedJournal {
    file: Box<dyn Journal>,
    changes: Arc<Mutex<Vec<ChangeSet>>>,
    fail_claim: bool,
    claim: bool,
    reject: Option<RejectCommit>,
}

impl Journal for ObservedJournal {
    fn migration(
        &mut self,
    ) -> Result<&mut dyn engine::persistence::MigrationJournal, JournalError> {
        self.file.migration()
    }

    fn load_state(&mut self) -> Result<Option<LoadedState>, LoadError> {
        self.file.load_state()
    }
    fn store_id(&self) -> Result<[u8; 16], JournalError> {
        self.file.store_id()
    }
    fn append(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: Option<&Snapshot>,
    ) -> Result<(), JournalError> {
        if self.reject.as_mut().is_some_and(|reject| reject(commit)) {
            return Err(JournalError::Encoding);
        }
        self.claim |= commit.request == "claimMail";
        self.changes.lock().unwrap().push(commit.clone());
        self.file.append(sequence, schema, commit, checkpoint)
    }
    fn sync(&mut self) -> Result<u64, JournalError> {
        if self.claim && self.fail_claim {
            Err(JournalError::Unavailable)
        } else {
            self.file.sync()
        }
    }
    fn checkpoint(&mut self, snapshot: &Snapshot) -> Result<(), JournalError> {
        self.file.checkpoint(snapshot)
    }
}
