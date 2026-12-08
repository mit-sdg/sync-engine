//! Owned state exchanged between a store and its journal.

mod replay;
mod schema;
mod storage;

use std::{error::Error, fmt};

pub(crate) use replay::restore;
pub use schema::{Alias, Atom, Block, BlockKind, Collection, Field, Row, SchemaDescription, Stage};
pub(crate) use storage::{Persistence, Selection, Storage, collect};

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
    /// The latest durable commit, including commits covered by the checkpoint.
    pub last_trace: TraceId,
}

/// The application's synchronous persistence boundary.
pub trait Journal {
    /// Loads an existing store, or returns `None` for a new store.
    fn load(&mut self) -> Result<Option<Replay>, String>;

    /// Publishes a commit durably.
    ///
    /// A checkpoint already includes this commit and starts the current schema's replay.
    /// Failure stops the application.
    fn append(
        &mut self,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: Option<&Snapshot>,
    ) -> Result<(), String>;
}

/// A shareable journal for in-process tests.
#[derive(Clone, Default)]
pub struct MemoryJournal(std::rc::Rc<std::cell::RefCell<Option<Replay>>>);

impl Journal for MemoryJournal {
    fn load(&mut self) -> Result<Option<Replay>, String> {
        Ok(self.0.borrow().clone())
    }

    fn append(
        &mut self,
        schema: &SchemaDescription,
        commit: &ChangeSet,
        checkpoint: Option<&Snapshot>,
    ) -> Result<(), String> {
        let mut history = self.0.borrow_mut();
        let replay = history.get_or_insert_with(|| Replay {
            schema: schema.clone(),
            snapshot: None,
            changes: Vec::new(),
            last_trace: commit.trace,
        });
        if let Some(checkpoint) = checkpoint {
            replay.schema = schema.clone();
            replay.snapshot = Some(checkpoint.clone());
            replay.changes.clear();
        } else {
            replay.changes.push(commit.clone());
        }
        replay.last_trace = commit.trace;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    Journal(String),
    Schema(Vec<SchemaIssue>),
    State { block: String, detail: String },
    Promises(Vec<Fault>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemaIssue {
    RemovedBlock(String),
    ChangedBlock(String),
    RemovedField(String),
    RequiredField(String),
    ChangedType(String),
    ChangedValueNormalization(String),
    ChangedParameter(String),
    InvalidAlias { original: String, current: String },
}

impl fmt::Display for SchemaIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RemovedBlock(name) => write!(f, "Removed stored declaration {name}"),
            Self::ChangedBlock(name) => write!(f, "Changed kind of stored declaration {name}"),
            Self::RemovedField(name) => write!(f, "Removed stored field {name}"),
            Self::RequiredField(name) => write!(f, "New required field {name}"),
            Self::ChangedType(name) => write!(f, "Changed type of stored field {name}"),
            Self::ChangedValueNormalization(name) => {
                write!(f, "Changed normalization of value type {name}")
            }
            Self::ChangedParameter(name) => {
                write!(f, "Changed identity origins of parameter {name}")
            }
            Self::InvalidAlias { original, current } => {
                write!(f, "Invalid stored name alias {original} to {current}")
            }
        }
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Journal(detail) => write!(f, "Journal load failed: {detail}"),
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

impl Error for LoadError {}
