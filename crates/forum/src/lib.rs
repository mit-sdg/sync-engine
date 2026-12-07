//! Forum concepts and their generated interfaces.

#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

macro_rules! text_values {
    ($($name:ident),+ $(,)?) => {$(
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        pub struct $name(pub String);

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

pub mod authenticating;
pub mod bookmarking;
pub mod categorizing;
pub mod flagging;
pub mod hosting;
pub mod locking;
pub mod mailing;
pub mod notifying;
pub mod pinning;
pub mod profiling;
pub mod reacting;
pub mod resolving;
pub mod roling;
pub mod sessioning;
pub mod subscribing;
pub mod tagging;
pub mod tracking;
