use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};

use engine::{
    Served,
    persistence::{
        ChangeSet, CheckpointRequest, Journal, JournalError, JournalMaintenance, LoadError,
        LoadedState, LogGrowth, MigrationJournal, SchemaDescription, Snapshot,
    },
};
use persistence::OpenMode;

#[path = "../../../engine/tests/support/replay_oracle.rs"]
mod comparison;
use comparison::{Boundary, assert_matches, stored_snapshot};

type Rebuild = fn(LoadedState) -> Result<Snapshot, LoadError>;

pub struct Oracle {
    directory: PathBuf,
    copy: PathBuf,
    boundary: Arc<Mutex<Option<Boundary>>>,
    maintenance: Arc<AtomicBool>,
    rebuild: Rebuild,
    pub rollovers: usize,
    last_rollover: u64,
}

impl Oracle {
    pub fn open(
        directory: &Path,
        copy: &Path,
        mode: OpenMode,
        limit: u64,
        rebuild: Rebuild,
    ) -> (Box<dyn Journal>, Self) {
        let journal = persistence::open_with_snapshots(directory, mode, limit, rebuild).unwrap();
        let boundary = Arc::new(Mutex::new(None));
        let maintenance = Arc::new(AtomicBool::new(false));
        let witness = WitnessJournal {
            journal,
            boundary: boundary.clone(),
            maintenance: maintenance.clone(),
        };
        (
            Box::new(witness),
            Self {
                directory: directory.into(),
                copy: copy.into(),
                boundary,
                maintenance,
                rebuild,
                rollovers: 0,
                last_rollover: 0,
            },
        )
    }

    pub fn maintain(&mut self, app: &impl Served, snapshot: impl FnOnce() -> Snapshot, now: u64) {
        self.maintenance.store(true, Relaxed);
        app.maintain_journal(now).unwrap();
        self.check_rollover(app, snapshot, now);
        self.maintenance.store(false, Relaxed);
    }

    fn check_rollover(&mut self, app: &impl Served, snapshot: impl FnOnce() -> Snapshot, now: u64) {
        let position = app.sequences();
        assert_eq!(position.committed, position.durable);
        let sequence = position.durable;
        if sequence == self.last_rollover
            || !self
                .directory
                .join(format!("log-{}", sequence + 1))
                .exists()
        {
            return;
        }
        let live = snapshot();
        let boundary = self.boundary(app);
        let loaded = self.check(&boundary, &live, History::Prefix);
        let rebuilt = (self.rebuild)(loaded).unwrap();
        assert_matches(&boundary, &live, &rebuilt, "fresh restored store");

        let name = format!("snap-{sequence}");
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.directory.join(&name).is_file() {
            assert!(Instant::now() < deadline, "missing {name}");
            app.maintain_journal(now).unwrap();
            thread::sleep(Duration::from_millis(1));
        }
        self.check(&boundary, &live, History::Snapshot);
        self.last_rollover = sequence;
        self.rollovers += 1;
    }

    pub fn check_tail(&self, app: &impl Served, live: &Snapshot) {
        let boundary = self.boundary(app);
        let loaded = self.check(&boundary, live, History::Latest);
        let rebuilt = (self.rebuild)(loaded).unwrap();
        assert_matches(
            &boundary,
            live,
            &rebuilt,
            "fresh restored store at test end",
        );
    }

    fn boundary(&self, app: &impl Served) -> Boundary {
        let boundary = self.boundary.lock().unwrap().clone().unwrap();
        let sequences = app.sequences();
        assert_eq!(boundary.sequence, sequences.durable);
        assert_eq!(boundary.sequence, sequences.committed);
        assert_eq!(Some(boundary.store), app.store_id());
        boundary
    }

    fn check(&self, boundary: &Boundary, live: &Snapshot, history: History) -> LoadedState {
        for entry in fs::read_dir(&self.copy).unwrap() {
            fs::remove_file(entry.unwrap().path()).unwrap();
        }
        // Retention keeps the previous checkpoint and its log until another boundary.
        for entry in fs::read_dir(&self.directory).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name();
            let Some((kind, number)) = name.to_str().and_then(|name| name.split_once('-')) else {
                continue;
            };
            if let Ok(number) = number.parse::<u64>()
                && history.includes(boundary.sequence, kind, number)
            {
                fs::copy(entry.path(), self.copy.join(name)).unwrap();
            }
        }
        let mut journal = persistence::open(&self.copy, OpenMode::Existing).unwrap();
        let loaded = journal.load_state().unwrap().unwrap();
        let label = match history {
            History::Prefix => "fresh prefix replay",
            History::Snapshot => "background snapshot",
            History::Latest => "fresh load at test end",
        };
        assert_eq!(
            *boundary,
            Boundary::loaded(journal.store_id().unwrap(), &loaded),
            "{label} metadata"
        );
        let raw = stored_snapshot(&loaded);
        assert_matches(boundary, live, &raw, label);
        loaded
    }
}

#[derive(Clone, Copy)]
enum History {
    Prefix,
    Snapshot,
    Latest,
}

impl History {
    fn includes(self, sequence: u64, kind: &str, number: u64) -> bool {
        match (self, kind) {
            (Self::Prefix, "log") => number <= sequence,
            (Self::Prefix, "snap") => number < sequence,
            (Self::Snapshot, "log") => number == sequence + 1,
            (Self::Snapshot, "snap") => number == sequence,
            (Self::Latest, "log") => number <= sequence + 1,
            (Self::Latest, "snap") => number <= sequence,
            _ => false,
        }
    }
}

struct WitnessJournal {
    journal: Box<dyn Journal>,
    boundary: Arc<Mutex<Option<Boundary>>>,
    maintenance: Arc<AtomicBool>,
}

impl WitnessJournal {
    fn loaded(&self, loaded: Option<&LoadedState>) -> Result<(), JournalError> {
        if let Some(loaded) = loaded {
            let boundary = Boundary::loaded(self.journal.store_id()?, loaded);
            *self.boundary.lock().unwrap() = Some(boundary);
        }
        Ok(())
    }

    fn appended(
        &self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
    ) -> Result<(), JournalError> {
        let mut boundary = self.boundary.lock().unwrap();
        let id = self.journal.store_id()?;
        let previous = boundary.as_ref().map_or(0, |value| value.now);
        *boundary = Some(Boundary {
            store: id,
            sequence,
            now: previous.max(commit.now),
            trace: commit.trace,
            schema: schema.clone(),
        });
        Ok(())
    }
}

impl Journal for WitnessJournal {
    fn store_id(&self) -> Result<[u8; 16], JournalError> {
        self.journal.store_id()
    }

    fn load_state(&mut self) -> Result<Option<LoadedState>, LoadError> {
        let loaded = self.journal.load_state()?;
        self.loaded(loaded.as_ref()).map_err(LoadError::Journal)?;
        Ok(loaded)
    }

    fn migration(&mut self) -> Result<&mut dyn MigrationJournal, JournalError> {
        Ok(self)
    }

    fn append(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: Option<&Snapshot>,
    ) -> Result<(), JournalError> {
        self.journal.append(sequence, schema, commit, checkpoint)?;
        self.appended(sequence, schema, commit)
    }

    fn sync(&mut self) -> Result<u64, JournalError> {
        self.journal.sync()
    }

    fn log_growth(&self) -> Option<LogGrowth> {
        self.journal.log_growth()
    }

    fn maintain(&mut self, now: u64) -> Result<JournalMaintenance, LoadError> {
        // The harness captures under the writer's durability barrier.
        if self.maintenance.load(Relaxed) {
            self.journal.maintain(now)
        } else {
            Ok(JournalMaintenance::Continue)
        }
    }

    fn finish(&mut self) -> Result<JournalMaintenance, LoadError> {
        self.journal.finish()
    }

    fn request_checkpoint(&mut self) -> Result<CheckpointRequest, LoadError> {
        self.journal.request_checkpoint()
    }

    fn checkpoint(&mut self, snapshot: &Snapshot) -> Result<(), JournalError> {
        self.journal.checkpoint(snapshot)
    }
}

impl MigrationJournal for WitnessJournal {
    fn load_for_migration(&mut self) -> Result<Option<LoadedState>, LoadError> {
        let loaded = self
            .journal
            .migration()
            .map_err(LoadError::Journal)?
            .load_for_migration()?;
        self.loaded(loaded.as_ref()).map_err(LoadError::Journal)?;
        Ok(loaded)
    }

    fn finish_load(&mut self) -> Result<(), JournalError> {
        self.journal.migration()?.finish_load()
    }

    fn append_migration(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: &Snapshot,
    ) -> Result<(), JournalError> {
        self.journal
            .migration()?
            .append_migration(sequence, schema, commit, checkpoint)?;
        self.appended(sequence, schema, commit)
    }
}
