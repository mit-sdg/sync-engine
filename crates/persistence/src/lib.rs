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

use std::{
    fs::{DirBuilder, File, TryLockError},
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

use engine::{
    TraceId,
    persistence::{
        ChangeSet, Journal, JournalError, LoadError, LoadedState, LogGrowth, SchemaDescription,
        Snapshot,
    },
};

use codec::{Kind, StoreId};
use files::{Disk, FileLayer, catalog, io_error, path, restricted, sync_directory};
use recovery::{Boundary, History, Scan};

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

struct FileJournal<L> {
    directory: PathBuf,
    layer: L,
    mode: OpenMode,
    state: State,
    _lock: Lock,
}

struct Lock(File);

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

enum State {
    Unloaded,
    Empty,
    Loaded(Box<Active>),
    Failed,
}

struct Active {
    id: StoreId,
    file: File,
    path: PathBuf,
    sequence: u64,
    trace: TraceId,
    schema: SchemaDescription,
    checkpoint: Option<Boundary>,
    log_growth: Option<LogGrowth>,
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
        })
    }

    fn recover(&self) -> Result<(State, History), JournalError> {
        let catalog = catalog(&self.directory)?;
        let history = recovery::scan(&self.directory, &catalog, Scan::State { until: u64::MAX })?;
        let Some(path) = history.active.clone() else {
            return match self.mode {
                OpenMode::CreateIfMissing => Ok((State::Empty, history)),
                OpenMode::Existing => Err(JournalError::MissingStore {
                    directory: self.directory.clone(),
                }),
            };
        };
        let file = append_file(&path)?;
        if let Some(warning @ JournalError::Corrupt { at, .. }) = &history.tail {
            file.set_len(at.offset)
                .map_err(|error| io_error(&path, "truncate", error))?;
            self.sync(&file, &path)?;
            let _ = writeln!(
                io::stderr().lock(),
                "Warning: {warning}; truncated damaged final record"
            );
        } else {
            self.sync(&file, &path)?;
        }
        // A restored copy may still have dirty data in files other than the active log.
        for entry in catalog
            .logs
            .iter()
            .chain(&catalog.snapshots)
            .filter(|entry| entry.path != path)
        {
            let file = File::open(&entry.path)
                .map_err(|error| io_error(&entry.path, "open to sync", error))?;
            self.sync(&file, &entry.path)?;
        }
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
            trace: history.last_trace.ok_or(JournalError::Unavailable)?,
            schema,
            checkpoint,
            log_growth,
        };
        Ok((State::Loaded(Box::new(active)), history))
    }

    fn sync(&self, file: &File, path: &Path) -> Result<(), JournalError> {
        self.layer
            .sync_data(file)
            .map_err(|error| io_error(path, "sync data", error))
    }

    fn publish(&self, file: &Path, header: &[u8], data: &[u8]) -> Result<(), JournalError> {
        let pending = self.directory.join(".pending");
        match self.layer.remove(&pending) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(io_error(&pending, "remove", error)),
        }
        let mut output = restricted()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&pending)
            .map_err(|error| io_error(&pending, "create", error))?;
        self.layer
            .write(&mut output, header)
            .and_then(|()| self.layer.write(&mut output, data))
            .map_err(|error| io_error(&pending, "write", error))?;
        self.sync(&output, &pending)?;
        self.layer
            .rename(&pending, file)
            .map_err(|error| io_error(file, "publish", error))?;
        sync_directory(&self.layer, &self.directory)
    }

    fn segment(
        &self,
        sequence: u64,
        header: &[u8],
        record: &[u8],
    ) -> Result<(File, PathBuf), JournalError> {
        let path = path(&self.directory, Kind::Log, sequence);
        self.publish(&path, header, record)?;
        Ok((append_file(&path)?, path))
    }

    fn save(&self, active: &mut Active, snapshot: &Snapshot) -> Result<(), JournalError> {
        let sequence = active.sequence;
        let snapshot_path = path(&self.directory, Kind::Snapshot, sequence);
        if active
            .checkpoint
            .is_some_and(|checkpoint| checkpoint.sequence == sequence)
        {
            return Ok(());
        }
        let next = successor(sequence)?;
        let payload = codec::encode(&codec::snapshot_value(snapshot, active.trace))?;
        let data = frame::encode(sequence, &payload)?;
        let snapshot_header = header(active.id, Kind::Snapshot, &active.schema, sequence)?;
        let successor = self.segment(
            next,
            &header(active.id, Kind::Log, &active.schema, next)?,
            &[],
        )?;
        (active.file, active.path) = successor;
        self.publish(&snapshot_path, &snapshot_header, &data)?;
        self.retain(
            active,
            Boundary {
                sequence,
                log_start: next,
            },
        )
    }

    fn retain(&self, active: &mut Active, current: Boundary) -> Result<(), JournalError> {
        self.prune(current.sequence, active.checkpoint)?;
        active.checkpoint = Some(current);
        active.log_growth = None;
        Ok(())
    }

    fn prune(&self, current: u64, previous: Option<Boundary>) -> Result<(), JournalError> {
        let catalog = catalog(&self.directory)?;
        let mut removed = false;
        for file in catalog.snapshots {
            if file.sequence != current
                && previous.is_none_or(|previous| file.sequence != previous.sequence)
            {
                self.layer
                    .remove(&file.path)
                    .map_err(|error| io_error(&file.path, "remove", error))?;
                removed = true;
            }
        }
        // A retired snapshot must stay retired before removing its replay history.
        if removed {
            sync_directory(&self.layer, &self.directory)?;
        }
        for file in catalog.logs {
            if previous.is_some_and(|previous| file.sequence < previous.log_start) {
                self.layer
                    .remove(&file.path)
                    .map_err(|error| io_error(&file.path, "remove", error))?;
                sync_directory(&self.layer, &self.directory)?;
            }
        }
        Ok(())
    }
}

fn header(
    id: StoreId,
    kind: Kind,
    schema: &SchemaDescription,
    sequence: u64,
) -> Result<Vec<u8>, JournalError> {
    frame::encode(
        sequence,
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

impl<L: FileLayer> Journal for FileJournal<L> {
    fn load_state(&mut self) -> Result<Option<LoadedState>, LoadError> {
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

    fn append(
        &mut self,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: Option<&Snapshot>,
    ) -> Result<(), JournalError> {
        let prepared = (|| {
            let (sequence, existing) = match &self.state {
                State::Empty if checkpoint.is_none() => (1, None),
                State::Loaded(active) if (active.schema != *schema) == checkpoint.is_some() => {
                    (successor(active.sequence)?, Some(active.id))
                }
                _ => return Err(JournalError::Unavailable),
            };
            successor(sequence)?;
            let payload = codec::encode(&codec::commit_value(commit, checkpoint))?;
            let record = frame::encode(sequence, &payload)?;
            let id = if let Some(id) = existing {
                id
            } else {
                let mut id = [0; 16];
                getrandom::fill(&mut id).map_err(|error| {
                    io_error(&self.directory, "generate store identity for", error)
                })?;
                id
            };
            let header = if existing.is_none() || checkpoint.is_some() {
                Some(header(id, Kind::Log, schema, sequence)?)
            } else {
                None
            };
            Ok((sequence, record, id, header))
        })();
        let (sequence, record, id, header) = match prepared {
            Ok(prepared) => prepared,
            Err(JournalError::Encoding) => return Err(JournalError::Encoding),
            Err(error) => {
                self.state = State::Failed;
                return Err(error);
            }
        };
        let creating = matches!(self.state, State::Empty);
        let mut active = match (std::mem::replace(&mut self.state, State::Failed), header) {
            (State::Empty, Some(header)) => {
                let (file, path) = self.segment(sequence, &header, &record)?;
                Box::new(Active {
                    id,
                    file,
                    path,
                    sequence,
                    trace: commit.trace,
                    schema: schema.clone(),
                    checkpoint: None,
                    log_growth: None,
                })
            }
            (State::Loaded(mut active), header) => {
                if let Some(header) = header {
                    (active.file, active.path) = self.segment(sequence, &header, &record)?;
                    active.schema = schema.clone();
                } else {
                    self.layer
                        .write(&mut active.file, &record)
                        .map_err(|error| io_error(&active.path, "append", error))?;
                    self.sync(&active.file, &active.path)?;
                }
                active.sequence = sequence;
                active.trace = commit.trace;
                active
            }
            _ => return Err(JournalError::Unavailable),
        };
        if checkpoint.is_some() {
            self.retain(
                &mut active,
                Boundary {
                    sequence,
                    log_start: sequence,
                },
            )?;
        } else {
            recovery::record_growth(&mut active.log_growth, commit.now, record.len());
        }
        self.state = State::Loaded(active);
        if creating {
            let _ = writeln!(
                io::stderr().lock(),
                "created a new store at {}",
                self.directory.display()
            );
        }
        Ok(())
    }

    fn log_growth(&self) -> Option<LogGrowth> {
        match &self.state {
            State::Loaded(active) => active.log_growth,
            _ => None,
        }
    }

    fn checkpoint(&mut self, snapshot: &Snapshot) -> Result<(), JournalError> {
        let State::Loaded(mut active) = std::mem::replace(&mut self.state, State::Failed) else {
            return Err(JournalError::Unavailable);
        };
        self.save(&mut active, snapshot)?;
        self.state = State::Loaded(active);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
