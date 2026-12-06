//! The in-memory state engine for generated concepts.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod errors;
mod flow;
mod identity;
mod keys;
mod relations;
mod rows;
mod sequence;
mod set;
mod subject;

pub use errors::{Fault, FaultKind, Promise};
pub use flow::{Failure, Flow, Store};
pub use identity::{Origin, Ref};
pub use keys::KeyPart;
pub use relations::{Facts, Relations};
pub use rows::{Cell, Rows};
pub use sequence::{Order, Sequence};
pub use set::{Pairs, Set};
pub use subject::{Scope, Subject};
