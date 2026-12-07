//! Compile fixture for the repository's example concepts.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod categorizing;
pub mod composing;
pub mod featuring;
pub mod flagging;
pub mod listing;
pub mod name_checks;
pub mod publishing;
pub mod reviewing;
pub mod sessioning;
pub mod sharing;
pub mod surveying;
pub mod vouching;

#[cfg(test)]
pub mod containment_checks;
#[cfg(test)]
pub mod post_publishing;
#[cfg(test)]
mod principles;
#[cfg(test)]
pub mod store_checks;
#[cfg(test)]
mod tests;
