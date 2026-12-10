//! The in-memory state engine for generated concepts.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

#[cfg(test)]
extern crate self as engine;

pub mod application;
mod capabilities;
mod collection;
mod dispatch;
mod errors;
mod flow;
mod identity;
mod keys;
mod members;
pub mod persistence;
mod relations;
mod required;
mod row_ref;
mod savepoint;
mod sequence;
mod serving;
mod set;
#[cfg(debug_assertions)]
mod siblings;
mod single;
mod table;
pub mod wire;

pub use capabilities::{Condition, FromClock, FromLiteral, FromNumber, Number, PageBound, Sum};
pub use collection::{FieldRead, FieldTx, PairRow, RowSource};
pub use dispatch::{Call, Code, DispatchTrace, Reply, RequestEnd, TraceId};
pub use errors::{Fault, FaultKind, FaultReplay, Promise};
pub use flow::{EntropyUnavailable, Failure, Flow, Store, Time};
pub use identity::{Origin, Ref};
pub use keys::{Key, KeyPart};
pub use members::Members;
pub use relations::{Facts, Relations};
pub use required::{Required, RequiredRead, RequiredTx};
pub use row_ref::RowRef;
pub use savepoint::Mark;
pub use sequence::Sequence;
pub use serving::{CommitMode, CommitSequences, Request, RequestReply, Served};
pub use set::{Pairs, Set};
#[cfg(debug_assertions)]
pub use siblings::SiblingWrites;
pub use single::{
    Count, Single, SingleRead, SingleSubset, SingleSubsetRead, SingleSubsetTx, SingleTx,
};
pub use table::{Table, TableOrder, TableRead, TableSource, TableTx};
