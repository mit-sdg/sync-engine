//! Compile fixture for the repository's example concepts.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

macro_rules! wire_value {
    ($($name:ident),+ $(,)?) => {$(
        impl ::engine::wire::Wire for $name {
            fn encode(&self, cx: &::engine::wire::WireCx) -> ::engine::wire::Value {
                ::engine::wire::Wire::encode(&self.0, cx)
            }

            fn decode(
                value: &::engine::wire::Value,
                cx: &::engine::wire::WireCx,
            ) -> Result<Self, ::engine::wire::BadInput> {
                ::engine::wire::Wire::decode(value, cx).map(Self)
            }
        }
    )+};
}

pub mod accounting;
pub mod blog;
pub mod categorizing;
pub mod composing;
pub mod featuring;
pub mod flagging;
pub mod listing;
pub mod name_checks;
pub mod posting;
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
#[cfg(test)]
mod wire_tests;

/// Blog's computations and views written in Rust.
pub struct Computing;
