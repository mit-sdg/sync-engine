//! The in-memory state engine for generated concepts.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod errors;
mod flow;
mod identity;
mod keys;
mod members;
mod relations;
mod row_ref;
mod rows;
mod sequence;
mod set;
mod single;
mod single_subset;
mod table;

pub use errors::{Fault, FaultKind, Promise};
pub use flow::{Failure, Flow, Store};
pub use identity::{Origin, Ref};
pub use keys::{Key, KeyPart};
pub use members::Members;
pub use relations::{Facts, Relations};
pub use row_ref::RowRef;
pub use sequence::Sequence;
pub use set::{Pairs, Set};
pub use single::{Count, Single, SingleTx};
pub use single_subset::{SingleSubset, SingleSubsetTx};
pub use table::{Table, TableOrder, TableTx};

/// The references, memberships, and unique keys contributed by a row.
pub trait Row {
    fn facts(&self, _facts: &mut Facts) {}
}
