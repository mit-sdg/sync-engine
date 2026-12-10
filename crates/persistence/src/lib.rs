//! A synchronous file journal for an engine application.
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod codec;
mod files;
mod frame;
mod inspection;
mod recovery;
mod snapshots;

use std::{
    fs::{self, DirBuilder, File, TryLockError},
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

use engine::{
    TraceId,
    persistence::{
        ChangeSet, CheckpointRequest, Journal, JournalError, JournalMaintenance, LoadError,
        LoadedState, LogGrowth, MigrationJournal, SchemaDescription, Snapshot,
    },
};

use codec::{Kind, StoreId};
use files::{Disk, FileLayer, catalog, io_error, path, restricted, sync_directory};
use recovery::{Boundary, DamagedTail, History, Scan};

#[doc(hidden)]
pub use inspection::run as run_inspection;

/// Whether opening a journal may create a store.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OpenMode {
    Existing,
    CreateIfMissing,
}

/// Takes the exclusive lock on a journal directory.
pub fn open(
    directory: impl AsRef<Path>,
    mode: OpenMode,
) -> Result<Box<dyn Journal + Send>, JournalError> {
    Ok(Box::new(FileJournal::open(directory.as_ref(), mode, Disk)?))
}

/// Opens a journal that builds snapshots from closed log segments.
pub fn open_with_snapshots(
    directory: impl AsRef<Path>,
    mode: OpenMode,
    segment_bytes: u64,
    rebuild: impl Fn(LoadedState) -> Result<Snapshot, LoadError> + Send + 'static,
) -> Result<Box<dyn Journal + Send>, JournalError> {
    let mut journal = FileJournal::open(directory.as_ref(), mode, Disk)?;
    journal.snapshots = Some(snapshots::Schedule::start(
        &journal.directory,
        Disk,
        segment_bytes,
        Box::new(rebuild),
    )?);
    Ok(Box::new(journal))
}

/// Replays a journal for verification without creating or repairing files.
pub fn read_state(directory: impl AsRef<Path>) -> Result<LoadedState, LoadError> {
    read_store(directory.as_ref()).map(|(_, loaded)| loaded)
}

fn read_store(directory: &Path) -> Result<(StoreId, LoadedState), LoadError> {
    let lock_path = directory.join("LOCK");
    let _lock = match File::open(&lock_path) {
        Ok(file) => {
            file.try_lock_shared()
                .map_err(|error| match error {
                    TryLockError::WouldBlock => JournalError::Locked {
                        file: lock_path.clone(),
                    },
                    TryLockError::Error(error) => io_error(&lock_path, "lock", error),
                })
                .map_err(LoadError::Journal)?;
            Some(Lock(file))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(LoadError::Journal(io_error(&lock_path, "open", error))),
    };
    let files = catalog(directory).map_err(LoadError::Journal)?;
    let history = recovery::scan(directory, &files, Scan::State { until: u64::MAX })
        .map_err(LoadError::Journal)?;
    let id = history.id;
    match (id, history.into_state()?) {
        (Some(id), Some(loaded)) => Ok((id, loaded)),
        _ => Err(LoadError::Journal(JournalError::MissingStore {
            directory: directory.into(),
        })),
    }
}

struct FileJournal<L> {
    directory: PathBuf,
    layer: L,
    mode: OpenMode,
    state: State,
    repair: Option<Repair>,
    snapshots: Option<snapshots::Schedule>,
    _lock: Lock,
}

struct Repair {
    files: files::Catalog,
    tail: Option<DamagedTail>,
}

struct Lock(File);

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

enum State {
    Unloaded,
    Empty(StoreId),
    Loaded(Box<Active>),
    Failed,
}

struct Active {
    id: StoreId,
    file: File,
    path: PathBuf,
    sequence: u64,
    durable: u64,
    publication: Option<Publication>,
    trace: TraceId,
    committed_now: u64,
    schema: SchemaDescription,
    checkpoint: Option<Boundary>,
    start: u64,
    segment_growth: Option<LogGrowth>,
    log_growth: Option<LogGrowth>,
}

impl Active {
    fn target(&self) -> snapshots::Target {
        snapshots::Target {
            sequence: self.sequence,
            id: self.id,
            trace: self.trace,
            now: self.committed_now,
            schema: self.schema.clone(),
        }
    }
}

enum Publication {
    Create,
    SchemaChange,
}

impl<L: FileLayer> FileJournal<L> {
    fn open(directory: &Path, mode: OpenMode, layer: L) -> Result<Self, JournalError> {
        if mode == OpenMode::CreateIfMissing {
            match DirBuilder::new().mode(0o700).create(directory) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(io_error(directory, "create directory", error)),
            }
        }
        let directory = directory.canonicalize().map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound && mode == OpenMode::Existing {
                JournalError::MissingStore {
                    directory: directory.into(),
                }
            } else {
                io_error(directory, "resolve directory", error)
            }
        })?;
        let lock_path = directory.join("LOCK");
        let lock = restricted()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)
            .map_err(|error| io_error(&lock_path, "open", error))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(JournalError::Locked { file: lock_path }),
            Err(TryLockError::Error(error)) => return Err(io_error(&lock_path, "lock", error)),
        }
        let lock = Lock(lock);
        if let Some(parent) = directory.parent() {
            sync_directory(&layer, parent)?;
        }
        sync_directory(&layer, &directory)?;
        Ok(Self {
            directory,
            layer,
            mode,
            state: State::Unloaded,
            _lock: lock,
            repair: None,
            snapshots: None,
        })
    }

    fn recover(&mut self) -> Result<(State, History), JournalError> {
        let catalog = catalog(&self.directory)?;
        let mut history =
            recovery::scan(&self.directory, &catalog, Scan::State { until: u64::MAX })?;
        let Some(path) = history.active.clone() else {
            return match self.mode {
                OpenMode::CreateIfMissing => {
                    let mut id = [0; 16];
                    getrandom::fill(&mut id).map_err(|error| {
                        io_error(&self.directory, "generate store identity for", error)
                    })?;
                    Ok((State::Empty(id), history))
                }
                OpenMode::Existing => Err(JournalError::MissingStore {
                    directory: self.directory.clone(),
                }),
            };
        };
        let file = append_file(&path)?;
        for warning in &history.damaged_snapshots {
            let _ = writeln!(
                io::stderr().lock(),
                "Warning: {warning}; skipping damaged snapshot"
            );
        }
        let id = history.id.ok_or(JournalError::Unavailable)?;
        let sequence = history.last;
        let checkpoint = history.retained;
        let log_growth = history.log_growth;
        let schema = history.schema().ok_or(JournalError::Unavailable)?.clone();
        let active = Active {
            id,
            file,
            path,
            sequence,
            durable: sequence,
            publication: None,
            trace: history.last_trace.ok_or(JournalError::Unavailable)?,
            committed_now: history.committed_now,
            schema,
            checkpoint,
            start: history.active_start,
            segment_growth: history.segment_growth,
            log_growth,
        };
        self.repair = Some(Repair {
            files: catalog,
            tail: history.tail.take(),
        });
        Ok((State::Loaded(Box::new(active)), history))
    }

    fn sync_file(&self, file: &File, path: &Path) -> Result<(), JournalError> {
        self.layer
            .sync_data(file)
            .map_err(|error| io_error(path, "sync data", error))
    }

    fn files(&self) -> files::Publication<'_> {
        files::Publication {
            layer: &self.layer,
            directory: &self.directory,
        }
    }

    fn archive_migration_source(&self, source: &Active) -> Result<(), JournalError> {
        let archive = self
            .directory
            .join(format!("before-migration-{}", source.sequence));
        match fs::symlink_metadata(&archive) {
            Ok(metadata) if metadata.is_dir() => {
                let (id, loaded) = read_store(&archive)
                    .map_err(|error| io_error(&archive, "verify migration backup", error))?;
                if (id, loaded.last_sequence, &loaded.state.schema)
                    != (source.id, source.sequence, &source.schema)
                {
                    return Err(io_error(
                        &archive,
                        "verify migration backup",
                        "store identity, source sequence, or schema differs",
                    ));
                }
                return Ok(());
            }
            Ok(_) => {
                return Err(io_error(
                    &archive,
                    "verify migration backup",
                    "expected a directory",
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(io_error(&archive, "inspect migration backup", error)),
        }
        let pending = self.directory.join(".migration-backup");
        match fs::remove_dir_all(&pending) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(io_error(&pending, "remove migration backup", error)),
        }
        DirBuilder::new()
            .mode(0o700)
            .create(&pending)
            .map_err(|error| io_error(&pending, "create migration backup", error))?;
        let files = catalog(&self.directory)?;
        for entry in files.logs.iter().chain(&files.snapshots) {
            let name = entry.path.file_name().ok_or(JournalError::Unavailable)?;
            let path = pending.join(name);
            let mut input = entry.open()?;
            let mut output = restricted()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(|error| io_error(&path, "create migration backup", error))?;
            io::copy(&mut input, &mut output)
                .map_err(|error| io_error(&path, "copy migration backup", error))?;
            self.sync_file(&output, &path)?;
        }
        sync_directory(&self.layer, &pending)?;
        self.layer
            .rename(&pending, &archive)
            .map_err(|error| io_error(&archive, "publish migration backup", error))?;
        sync_directory(&self.layer, &self.directory)
    }

    fn rollover(&self, active: &mut Active) -> Result<Boundary, JournalError> {
        let next = successor(active.sequence)?;
        if active.start < next {
            let path = path(&self.directory, Kind::Log, next);
            let files = self.files();
            let header = header(active.id, Kind::Log, &active.schema, next)?;
            let file = files.stage(Kind::Log, &header, &[])?;
            files.publish(Kind::Log, &file, &path)?;
            (active.file, active.path, active.start) = (file, path, next);
            active.segment_growth = None;
        }
        Ok(Boundary {
            sequence: active.sequence,
            log_start: next,
        })
    }

    fn schedule_snapshot(&mut self, request: snapshots::Request) -> Result<bool, LoadError> {
        let State::Loaded(mut active) = std::mem::replace(&mut self.state, State::Failed) else {
            return Err(LoadError::Journal(JournalError::Unavailable));
        };
        let started = std::time::Instant::now();
        self.rollover(&mut active).map_err(LoadError::Journal)?;
        let durable = active.durable;
        if let Some(schedule) = &mut self.snapshots {
            schedule.submit(active.target(), started.elapsed(), request);
        }
        self.state = State::Loaded(active);
        self.snapshots
            .as_mut()
            .map_or(Ok(false), |schedule| schedule.check(durable))
    }

    fn retain(&self, active: &mut Active, current: Boundary) -> Result<(), JournalError> {
        let previous = active.checkpoint;
        self.files().prune(
            current.sequence,
            previous,
            previous.map(|boundary| boundary.log_start),
        )?;
        active.checkpoint = Some(current);
        active.log_growth = None;
        Ok(())
    }
}

fn header(
    id: StoreId,
    kind: Kind,
    schema: &SchemaDescription,
    sequence: u64,
) -> Result<Vec<u8>, JournalError> {
    let synced_through = match kind {
        Kind::Log => sequence.saturating_sub(1),
        Kind::Snapshot => sequence,
    };
    frame::encode(
        sequence,
        synced_through,
        &codec::encode(&codec::header_value(id, kind, schema))?,
    )
}

fn successor(sequence: u64) -> Result<u64, JournalError> {
    sequence.checked_add(1).ok_or(JournalError::Encoding)
}

fn append_file(path: &Path) -> Result<File, JournalError> {
    restricted()
        .read(true)
        .append(true)
        .open(path)
        .map_err(|error| io_error(path, "open for append", error))
}

impl<L: FileLayer + Send> Journal for FileJournal<L> {
    fn store_id(&self) -> Result<[u8; 16], JournalError> {
        match &self.state {
            State::Empty(id) => Ok(*id),
            State::Loaded(active) => Ok(active.id),
            _ => Err(JournalError::Unavailable),
        }
    }

    fn load_state(&mut self) -> Result<Option<LoadedState>, LoadError> {
        let loaded = self.load_for_migration()?;
        self.finish_load().map_err(LoadError::Journal)?;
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
        if self.repair.is_some() {
            return Err(JournalError::Unavailable);
        }
        let prepared = (|| {
            let (id, new_store) = match &self.state {
                State::Empty(id) if sequence == 1 && checkpoint.is_none() => (*id, true),
                State::Loaded(active)
                    if successor(active.sequence)? == sequence
                        && active.publication.is_none()
                        && (active.schema != *schema) == checkpoint.is_some()
                        && (checkpoint.is_none() || active.sequence == active.durable) =>
                {
                    (active.id, false)
                }
                _ => return Err(JournalError::Unavailable),
            };
            successor(sequence)?;
            let payload = codec::encode(&codec::commit_value(commit, checkpoint))?;
            let synced_through = match &self.state {
                State::Loaded(active) => active.durable,
                _ => 0,
            };
            let record = frame::encode(sequence, synced_through, &payload)?;
            let header = if new_store || checkpoint.is_some() {
                Some(header(id, Kind::Log, schema, sequence)?)
            } else {
                None
            };
            Ok((record, id, header))
        })();
        let (record, id, header) = match prepared {
            Ok(prepared) => prepared,
            Err(JournalError::Encoding) => return Err(JournalError::Encoding),
            Err(error) => {
                self.state = State::Failed;
                return Err(error);
            }
        };
        let mut active = match (std::mem::replace(&mut self.state, State::Failed), header) {
            (State::Empty(_), Some(header)) => Box::new(Active {
                id,
                file: self.files().stage(Kind::Log, &header, &record)?,
                path: path(&self.directory, Kind::Log, sequence),
                sequence,
                durable: 0,
                publication: Some(Publication::Create),
                trace: commit.trace,
                committed_now: commit.now,
                schema: schema.clone(),
                checkpoint: None,
                start: sequence,
                segment_growth: None,
                log_growth: None,
            }),
            (State::Loaded(mut active), header) => {
                if let Some(header) = header {
                    active.file = self.files().stage(Kind::Log, &header, &record)?;
                    active.path = path(&self.directory, Kind::Log, sequence);
                    active.start = sequence;
                    active.segment_growth = None;
                    active.publication = Some(Publication::SchemaChange);
                    active.schema = schema.clone();
                } else {
                    self.layer
                        .write(&mut active.file, &record)
                        .map_err(|error| io_error(&active.path, "append", error))?;
                }
                active.sequence = sequence;
                active.trace = commit.trace;
                active.committed_now = active.committed_now.max(commit.now);
                active
            }
            _ => return Err(JournalError::Unavailable),
        };
        if checkpoint.is_none() {
            recovery::record_growth(&mut active.log_growth, commit.now, record.len());
            recovery::record_growth(&mut active.segment_growth, commit.now, record.len());
        }
        self.state = State::Loaded(active);
        Ok(())
    }

    fn sync(&mut self) -> Result<u64, JournalError> {
        if matches!(self.state, State::Empty(_)) {
            return Ok(0);
        }
        let State::Loaded(mut active) = std::mem::replace(&mut self.state, State::Failed) else {
            return Err(JournalError::Unavailable);
        };
        let sequence = active.sequence;
        if let Some(publication) = active.publication.take() {
            self.files()
                .publish(Kind::Log, &active.file, &active.path)?;
            match publication {
                Publication::Create => {
                    let _ = writeln!(
                        io::stderr().lock(),
                        "created a new store at {}",
                        self.directory.display(),
                    );
                }
                Publication::SchemaChange => self.retain(
                    &mut active,
                    Boundary {
                        sequence,
                        log_start: sequence,
                    },
                )?,
            }
        } else if active.durable != sequence {
            self.sync_file(&active.file, &active.path)?;
        }
        active.durable = sequence;
        self.state = State::Loaded(active);
        Ok(sequence)
    }

    fn log_growth(&self) -> Option<LogGrowth> {
        match &self.state {
            State::Loaded(active) if self.snapshots.is_none() => active.log_growth,
            _ => None,
        }
    }

    fn maintain(&mut self, now: u64) -> Result<JournalMaintenance, LoadError> {
        let (Some(schedule), State::Loaded(active)) = (&mut self.snapshots, &self.state) else {
            return Ok(JournalMaintenance::Continue);
        };
        if active.durable != active.sequence || active.sequence == 0 {
            return Ok(JournalMaintenance::Continue);
        }
        if schedule.check(active.durable)? {
            return Ok(JournalMaintenance::RepairSnapshot);
        }
        let due = active
            .segment_growth
            .is_some_and(|growth| schedule.due(growth, now));
        let closed = !schedule.submitted(active.sequence)
            && active.start > active.sequence
            && active
                .checkpoint
                .is_none_or(|saved| saved.sequence < active.sequence);
        if (due || closed) && self.schedule_snapshot(snapshots::Request::Automatic)? {
            return Ok(JournalMaintenance::RepairSnapshot);
        }
        Ok(JournalMaintenance::Continue)
    }

    fn finish(&mut self) -> Result<JournalMaintenance, LoadError> {
        if let Some(schedule) = &mut self.snapshots
            && schedule.finish()?
        {
            return Ok(JournalMaintenance::RepairSnapshot);
        }
        Ok(JournalMaintenance::Continue)
    }

    fn request_checkpoint(&mut self) -> Result<CheckpointRequest, LoadError> {
        let Some(schedule) = &self.snapshots else {
            return Ok(CheckpointRequest::Snapshot);
        };
        if schedule.repairing() {
            return Ok(CheckpointRequest::Snapshot);
        }
        if !matches!(&self.state, State::Loaded(active) if active.sequence == active.durable) {
            return Err(LoadError::CheckpointPendingSync);
        }
        if self.schedule_snapshot(snapshots::Request::Explicit)? {
            Ok(CheckpointRequest::Snapshot)
        } else {
            Ok(CheckpointRequest::Queued)
        }
    }

    fn checkpoint(&mut self, snapshot: &Snapshot) -> Result<(), JournalError> {
        let State::Loaded(mut active) = std::mem::replace(&mut self.state, State::Failed) else {
            return Err(JournalError::Unavailable);
        };
        if active.durable != active.sequence {
            self.state = State::Loaded(active);
            return Err(JournalError::Unavailable);
        }
        let repairing = match &self.snapshots {
            Some(schedule) if schedule.repairing() => true,
            Some(_) => {
                self.state = State::Loaded(active);
                return Err(JournalError::Unavailable);
            }
            None => false,
        };
        if repairing
            || active
                .checkpoint
                .is_none_or(|saved| saved.sequence != active.sequence)
        {
            let current = self.rollover(&mut active)?;
            snapshots::save(&self.files(), &active.target(), snapshot)?;
            if repairing {
                // The previous generation needs the damaged segment.
                self.files()
                    .prune(current.sequence, None, Some(current.log_start))?;
                if let Some(schedule) = &mut self.snapshots {
                    schedule.repaired(current);
                }
                active.checkpoint = Some(current);
                active.log_growth = None;
                snapshots::report(format_args!(
                    "Repaired journal with live snapshot at sequence {}",
                    current.sequence
                ));
            } else {
                self.retain(&mut active, current)?;
            }
        }
        self.state = State::Loaded(active);
        Ok(())
    }
}

impl<L: FileLayer + Send> MigrationJournal for FileJournal<L> {
    fn load_for_migration(&mut self) -> Result<Option<LoadedState>, LoadError> {
        if !matches!(self.state, State::Unloaded) {
            return Err(LoadError::Journal(JournalError::Unavailable));
        }
        self.state = State::Failed;
        let (state, history) = self.recover().map_err(LoadError::Journal)?;
        let loaded = history.into_state()?;
        if let State::Loaded(active) = &state {
            let _ = writeln!(
                io::stderr().lock(),
                "loaded the store at {} through sequence {}",
                self.directory.display(),
                active.sequence
            );
        }
        self.state = state;
        Ok(loaded)
    }

    fn finish_load(&mut self) -> Result<(), JournalError> {
        let Some(repair) = self.repair.take() else {
            return Ok(());
        };
        let State::Loaded(active) = std::mem::replace(&mut self.state, State::Failed) else {
            return Err(JournalError::Unavailable);
        };
        let (file, path) = (&active.file, &active.path);
        if let Some(tail) = repair.tail {
            file.set_len(tail.at.offset)
                .map_err(|error| io_error(path, "truncate", error))?;
            self.sync_file(file, path)?;
            let _ = writeln!(
                io::stderr().lock(),
                "Warning: {tail}; truncated damaged log suffix"
            );
        } else {
            self.sync_file(file, path)?;
        }
        // The files needed for recovery may be a restored copy with dirty data.
        let checkpoint = active.checkpoint;
        let needed_logs = repair.files.logs.iter().filter(|entry| {
            entry.path != *path && checkpoint.is_none_or(|saved| entry.sequence >= saved.log_start)
        });
        let needed_snapshot = repair
            .files
            .snapshots
            .iter()
            .filter(|entry| checkpoint.is_some_and(|saved| entry.sequence == saved.sequence));
        for entry in needed_logs.chain(needed_snapshot) {
            let file = File::open(&entry.path)
                .map_err(|error| io_error(&entry.path, "open to sync", error))?;
            self.sync_file(&file, &entry.path)?;
        }
        self.state = State::Loaded(active);
        Ok(())
    }

    fn append_migration(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: &Snapshot,
    ) -> Result<(), JournalError> {
        let State::Loaded(source) = &self.state else {
            return Err(JournalError::Unavailable);
        };
        if self.repair.is_some()
            || source.durable != source.sequence
            || successor(source.sequence)? != sequence
            || source.schema == *schema
            || source.publication.is_some()
        {
            return Err(JournalError::Unavailable);
        }
        self.archive_migration_source(source)?;
        self.append(sequence, schema, commit, Some(checkpoint))
    }
}

#[cfg(test)]
mod tests;
