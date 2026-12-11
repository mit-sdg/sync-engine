//! Owned state exchanged between a store and its journal.

mod error;
mod memory;
pub mod migration;
#[cfg(test)]
#[path = "../tests/support/replay_oracle.rs"]
mod oracle;
mod order;
mod parameters;
mod replay;
mod schema;
mod state;
mod storage;

use std::{error::Error, fmt};

pub use error::{JournalError, JournalLocation};
pub use memory::MemoryJournal;
pub use order::OrderEdit;
pub(crate) use order::{OrderMembership, check_permutation};
pub(crate) use replay::restore;
pub(crate) use schema::renamed;
pub use schema::{
    AfterPayload, Alias, Atom, Block, BlockKind, Collection, Field, Row, SchemaDescription, Stage,
};
pub use state::{BlockState, LoadedState, StateBuilder, StoredState};
pub(crate) use storage::{Persistence, Selection, Storage, collect, stored_wire};

use crate::{Fault, TraceId, wire::Value};

/// The committed value of one named piece of state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Counter {
        block: String,
        last: u64,
    },
    Row {
        block: String,
        id: String,
        value: Option<Value>,
    },
    Singleton {
        block: String,
        value: Option<Value>,
    },
    OrderEdits {
        block: String,
        edits: Vec<OrderEdit>,
    },
    Order {
        block: String,
        members: Vec<String>,
    },
}

impl Change {
    fn block(&self) -> &str {
        match self {
            Self::Counter { block, .. }
            | Self::Row { block, .. }
            | Self::Singleton { block, .. }
            | Self::OrderEdits { block, .. }
            | Self::Order { block, .. } => block,
        }
    }
}

/// The complete committed store in declaration order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub state: Vec<Change>,
}

/// One writing flow and its audit metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeSet {
    pub request: String,
    pub now: u64,
    pub trace: TraceId,
    pub changes: Vec<Change>,
}

/// An optional checkpoint and the ordered commits after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay {
    pub schema: SchemaDescription,
    pub snapshot: Option<Snapshot>,
    pub changes: Vec<ChangeSet>,
    pub last_sequence: u64,
    pub last_trace: TraceId,
    pub committed_now: u64,
    /// The file containing the replay schema, when available.
    pub source: Option<JournalLocation>,
}

/// Committed records since the latest snapshot.
#[derive(Clone, Copy, Debug)]
pub struct LogGrowth {
    pub bytes: u64,
    /// Wall clock time of the oldest record, in milliseconds since the epoch.
    pub since: u64,
}

/// Maintenance requested at a durable writer boundary.
pub enum JournalMaintenance {
    Continue,
    RepairSnapshot,
}

/// How the journal handles an explicit checkpoint.
#[derive(PartialEq, Eq)]
pub enum CheckpointRequest {
    Queued,
    Snapshot,
}

/// The application's synchronous persistence boundary.
pub trait Journal: Send {
    /// The journal header's store identity, available after load.
    fn store_id(&self) -> Result<[u8; 16], JournalError>;

    /// Loads and checks an existing store, or returns `None` for a new store.
    fn load_state(&mut self) -> Result<Option<LoadedState>, LoadError>;

    /// The journal's explicit migration capability.
    fn migration(&mut self) -> Result<&mut dyn MigrationJournal, JournalError> {
        Err(JournalError::MigrationUnsupported)
    }

    /// Appends a commit without making it durable.
    ///
    /// A transition checkpoint includes the complete state for the current schema.
    /// Encoding failure writes nothing and faults only the flow. Other failures stop the application.
    fn append(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: Option<&Snapshot>,
    ) -> Result<(), JournalError>;

    /// Makes all appended records durable and returns the durable sequence.
    fn sync(&mut self) -> Result<u64, JournalError>;

    /// Committed records since the latest snapshot, if tracked and nonempty.
    fn log_growth(&self) -> Option<LogGrowth> {
        None
    }

    /// Maintains the journal and checks the background checkpointer.
    fn maintain(&mut self, _now: u64) -> Result<JournalMaintenance, LoadError> {
        Ok(JournalMaintenance::Continue)
    }

    /// Finishes outstanding journal work while the live store is available.
    fn finish(&mut self) -> Result<JournalMaintenance, LoadError> {
        Ok(JournalMaintenance::Continue)
    }

    /// Requests a checkpoint at the current durable sequence.
    fn request_checkpoint(&mut self) -> Result<CheckpointRequest, LoadError> {
        Ok(CheckpointRequest::Snapshot)
    }

    /// Saves the current state at a durability barrier.
    fn checkpoint(&mut self, snapshot: &Snapshot) -> Result<(), JournalError>;
}

/// Journal operations that preserve the migration recovery boundary.
pub trait MigrationJournal {
    /// Loads without repairing the journal until validation succeeds.
    fn load_for_migration(&mut self) -> Result<Option<LoadedState>, LoadError>;

    /// Completes writable recovery after validation.
    fn finish_load(&mut self) -> Result<(), JournalError>;

    /// Appends a migration checkpoint and retains the source for rollback.
    fn append_migration(
        &mut self,
        sequence: u64,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: &Snapshot,
    ) -> Result<(), JournalError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    Journal(JournalError),
    At {
        location: JournalLocation,
        error: Box<LoadError>,
    },
    TraceExhausted,
    Migration(String),
    CheckpointPendingCommit,
    CheckpointPendingSync,
    Schema(Vec<SchemaIssue>),
    State {
        block: String,
        detail: String,
    },
    Promises(Vec<Fault>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemaIssue {
    RemovedBlock(String),
    ChangedBlock(String),
    ChangedIdentitySource(String),
    ChangedStage(String),
    RemovedField(String),
    RequiredField(String),
    ChangedType(String),
    ChangedOptionality(String),
    ChangedCollection(String),
    ChangedClassificationValues(String),
    ChangedIdentityKinds(String),
    ChangedValueNormalization(String),
    ChangedParameter(String),
    ChangedConcept(String),
    RemovedConcept(String),
    RemovedUnique { block: String, fields: Vec<String> },
    InvalidAlias { original: String, current: String },
}

impl fmt::Display for SchemaIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RemovedBlock(name) => write!(f, "Removed stored declaration {name}"),
            Self::ChangedBlock(name) => write!(f, "Changed kind of stored declaration {name}"),
            Self::ChangedIdentitySource(name) => {
                write!(f, "Changed identity source of stored declaration {name}")
            }
            Self::ChangedStage(name) => write!(f, "Changed definition of stored stage {name}"),
            Self::RemovedField(name) => write!(f, "Removed stored field {name}"),
            Self::RequiredField(name) => write!(f, "New required field {name}"),
            Self::ChangedType(name) => write!(f, "Changed type of stored field {name}"),
            Self::ChangedOptionality(name) => write!(f, "Changed optionality of {name}"),
            Self::ChangedCollection(name) => write!(f, "Changed collection of {name}"),
            Self::ChangedClassificationValues(name) => {
                write!(f, "Changed classification values of stored field {name}")
            }
            Self::ChangedIdentityKinds(name) => {
                write!(f, "Changed identity kinds of stored field {name}")
            }
            Self::ChangedValueNormalization(name) => {
                write!(f, "Changed normalization of value type {name}")
            }
            Self::ChangedParameter(name) => {
                write!(f, "Changed identity origins of parameter {name}")
            }
            Self::RemovedConcept(name) => write!(f, "Removed stored instance {name}"),
            Self::ChangedConcept(name) => write!(f, "Changed concept of stored instance {name}"),
            Self::RemovedUnique { block, fields } => {
                write!(f, "Removed unique key on {block} ({})", fields.join(", "))
            }
            Self::InvalidAlias { original, current } => {
                write!(f, "Invalid stored name alias {original} to {current}")
            }
        }
    }
}

impl From<JournalError> for LoadError {
    fn from(error: JournalError) -> Self {
        Self::Journal(error)
    }
}

impl LoadError {
    pub(crate) fn promises(
        mut faults: Vec<(Fault, Option<JournalLocation>)>,
        base: Option<JournalLocation>,
    ) -> Self {
        for (_, location) in &mut faults {
            if location.is_none() {
                *location = base.clone();
            }
        }
        let common = faults.first().and_then(|(_, location)| location.clone());
        if faults.iter().all(|(_, location)| *location == common) {
            Self::Promises(faults.into_iter().map(|(fault, _)| fault).collect()).at(common)
        } else {
            Self::Promises(
                faults
                    .into_iter()
                    .map(|(fault, location)| fault.with_location(location))
                    .collect(),
            )
        }
    }

    pub fn at(self, location: Option<JournalLocation>) -> Self {
        match location {
            Some(location) => Self::At {
                location,
                error: Box::new(self),
            },
            None => self,
        }
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::At { location, error } => write!(f, "{location}: {error}"),
            Self::CheckpointPendingSync => f.write_str("Snapshot requires durable state"),
            Self::CheckpointPendingCommit => f.write_str("Checkpoint requires the first commit"),
            Self::Migration(detail) => f.write_str(detail),
            Self::TraceExhausted => f.write_str("Commit trace numbers exhausted"),
            Self::Journal(error) => error.fmt(f),
            Self::State { block, detail } => write!(f, "Cannot load {block}: {detail}"),
            Self::Schema(issues) => {
                f.write_str("Incompatible stored schema")?;
                for issue in issues {
                    write!(f, "\n{issue}")?;
                }
                Ok(())
            }
            Self::Promises(faults) => {
                f.write_str("Stored state breaks promises")?;
                for fault in faults {
                    write!(f, "\n{fault}")?;
                }
                Ok(())
            }
        }
    }
}

impl Error for LoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Journal(error) => Some(error),
            Self::At { error, .. } => Some(error.as_ref()),
            _ => None,
        }
    }
}
