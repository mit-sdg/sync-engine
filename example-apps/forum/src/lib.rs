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
            fn shape() -> ::engine::wire::Shape {
                ::engine::wire::Shape::Text
            }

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
pub mod conversing;
pub mod flagging;
pub mod formatting;
pub mod hosting;
pub mod linking;
pub mod locking;
pub mod mailing;
pub mod notifying;
pub mod pinning;
pub mod posting;
pub mod profiling;
pub mod reacting;
pub mod resolving;
pub mod revising;
pub mod roling;
pub mod sessioning;
pub mod subscribing;
pub mod tagging;
pub mod tracking;
pub mod trashing;

mod computing;
pub use computing::Computing;

pub mod generated {
    include!(concat!(env!("OUT_DIR"), "/app.rs"));
}

/// Starts the in-memory forum with the supplied configuration and entropy.
pub fn start(
    computing: Computing,
    now: u64,
    seed: u64,
    entropy: impl FnMut(&mut [u8]) -> Result<(), engine::EntropyUnavailable> + Send + Sync + 'static,
) -> Result<generated::App, engine::Fault> {
    start_with_journal(computing, now, seed, entropy, None)
}

/// Starts the forum with an optional durable journal.
pub fn start_with_journal(
    computing: Computing,
    now: u64,
    seed: u64,
    entropy: impl FnMut(&mut [u8]) -> Result<(), engine::EntropyUnavailable> + Send + Sync + 'static,
    journal: Option<Box<dyn engine::persistence::Journal>>,
) -> Result<generated::App, engine::Fault> {
    let concepts = generated::Concepts {
        computing,
        authenticating: authenticating::Authenticating,
        bookmarking: bookmarking::Bookmarking,
        categorizing: categorizing::Categorizing,
        conversing: conversing::Conversing,
        flagging: flagging::Flagging,
        formatting: formatting::Formatting,
        hosting: hosting::Hosting,
        linking: linking::Linking,
        locking: locking::Locking,
        mailing: mailing::Mailing,
        notifying: notifying::Notifying,
        pinning: pinning::Pinning,
        posting: posting::Posting,
        profiling: profiling::Profiling,
        reacting: reacting::Reacting,
        resolving: resolving::Resolving,
        revising: revising::Revising,
        roling: roling::Roling,
        sessioning: sessioning::Sessioning,
        subscribing: subscribing::Subscribing,
        tagging: tagging::Tagging,
        tracking: tracking::Tracking,
        trashing: trashing::Trashing,
    };
    generated::App::start(generated::Initial {}, concepts, now, seed, entropy, journal)
}

/// The forum's HTTP contract.
pub fn http() -> transport_http::Contract {
    transport_http::Contract::new("/api")
        .session(transport_http::SessionCookie {
            name: "__Host-forum",
            input: "session",
            issue: "login",
            token: "session",
            expiry: "expiresAt",
            clear: &["logout", "changePassword"],
        })
        .status("InvalidBody", 400)
        .status("PasswordInvalidLength", 400)
        .status("UsernameInvalidChars", 400)
        .status("UsernameInvalidLength", 400)
        .status("ValidationFailed", 400)
        .status("InvalidCredentials", 401)
        .status("VerifierUnavailable", 500)
}

#[cfg(test)]
#[path = "../tests/wire_replay/mod.rs"]
mod wire_replay;
