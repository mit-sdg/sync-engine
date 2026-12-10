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

use engine::{
    Time,
    persistence::{
        Change, ChangeSet, Journal, JournalError, LoadError, LoadedState, SchemaDescription,
        Snapshot,
    },
};
use forum::{
    Computing,
    authenticating::values::{Email, Password, Username},
    drivers as forum_drivers,
    generated::{App, NotifyingNotificationId},
    notifying::values::Kind,
    posting::values::Content,
};
use transport_http::{Driver, DriverContext, ServeError, Settings, Wake, WriterHandle, serve};

use super::*;

const NOW: u64 = 10;
const ORIGIN: &str = "http://localhost:8080";

struct Harness {
    writer: WriterHandle<App>,
    context: DriverContext<App>,
    addr: SocketAddr,
    clock: Arc<AtomicU64>,
    stop: tokio::sync::oneshot::Sender<()>,
    thread: thread::JoinHandle<Result<(), ServeError>>,
}

impl Harness {
    fn open(journal: Option<Box<dyn Journal>>, now: u64) -> Self {
        let (context_tx, context_rx) = mpsc::sync_channel(1);
        let (bound_tx, bound_rx) = mpsc::sync_channel(1);
        let (stop, stopping) = tokio::sync::oneshot::channel();
        let clock = Arc::new(AtomicU64::new(now));
        let tick = Arc::clone(&clock);
        let addresses = forum_drivers::addresses();
        let thread = thread::spawn(move || {
            serve(
                move |now, _, _| start(journal, now),
                forum::http(),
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

    fn finish(self) -> Result<(), ServeError> {
        let _ = self.stop.send(());
        self.thread.join().unwrap()
    }
}

fn start(journal: Option<Box<dyn Journal>>, now: u64) -> Result<App, engine::Fault> {
    let mut draw = 0;
    forum::start_with_journal(
        Computing::new(ORIGIN.into(), None),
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

fn seed(app: &mut App) -> NotifyingNotificationId {
    app.without_reactions(NOW, 0, |direct| {
        let user = direct.authenticating.register(
            Username(USERNAME.into()),
            Password(PASSWORD.into()),
            Email("member@example.test".into()),
        )?;
        let post = direct
            .posting
            .create(user, Content("A post".into()), Time(NOW))?;
        direct
            .notifying
            .notify(user, Kind("reply".into()), post, None, Time(NOW))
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
