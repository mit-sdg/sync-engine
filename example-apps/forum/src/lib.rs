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
pub mod drivers;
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
pub mod timing;
pub mod tracking;
pub mod trashing;

mod computing;
mod migrations;
mod values;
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
    let history = journal
        .as_ref()
        .map(|_| migrations::history())
        .transpose()?;
    generated::App::start(
        initial(),
        concepts(computing),
        now,
        seed,
        entropy,
        generated::StartOptions {
            journal,
            migrations: history.as_ref(),
            ..Default::default()
        },
    )
}

fn initial() -> generated::Initial {
    generated::Initial {
        sessioning: sessioning::Initial {
            limits: sessioning::Limits {
                session_lifetime: sessioning::DEFAULT_LIFETIME,
            },
        },
    }
}

fn concepts(computing: Computing) -> generated::Concepts {
    generated::Concepts {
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
        timing: timing::Timing,
        tracking: tracking::Tracking,
        trashing: trashing::Trashing,
    }
}

/// Rebuilds a snapshot under the forum's current schema.
pub fn rebuild_snapshot(
    loaded: engine::persistence::LoadedState,
) -> Result<engine::persistence::Snapshot, engine::persistence::LoadError> {
    let installed = generated::App::install_store(
        initial(),
        |_| Err(engine::EntropyUnavailable),
        &generated::Aliases::default(),
        true,
    )
    .map_err(|fault| engine::persistence::LoadError::State {
        block: "forum".into(),
        detail: fault.to_string(),
    })?;
    installed.store.snapshot_from_loaded(
        &installed.wire,
        &generated::App::schema_description(),
        loaded,
    )
}

/// Checks the stored data with the same migrations used at startup.
pub fn verify_migration(
    loaded: engine::persistence::LoadedState,
) -> Result<engine::persistence::migration::MigrationReport, engine::Fault> {
    let installed = generated::App::install_store(
        initial(),
        |_| Err(engine::EntropyUnavailable),
        &generated::Aliases::default(),
        true,
    )?;
    Ok(installed.store.verify_migration(
        &installed.wire,
        &generated::App::schema_description(),
        loaded,
        &migrations::history()?,
    )?)
}

fn newest_after<T, Id: Eq>(
    members: impl DoubleEndedIterator<Item = T>,
    after: Option<Id>,
    id: impl Fn(&T) -> Id,
) -> impl Iterator<Item = T> {
    let mut members = members.rev();
    if let Some(after) = after {
        members.find(|member| id(member) == after);
    }
    members
}

fn earliest<T: Copy + Eq>(
    limit: usize,
    members: impl Iterator<Item = T>,
    cursor: Option<(T, engine::Time)>,
    mut eligible_time: impl FnMut(T) -> Option<engine::Time>,
) -> Vec<T> {
    if limit == 0 {
        return Vec::new();
    }
    let mut selected = std::collections::BTreeMap::new();
    let mut past_cursor = false;
    for (position, member) in members.enumerate() {
        if cursor.is_some_and(|(id, _)| id == member) {
            past_cursor = true;
            continue;
        }
        let Some(at) = eligible_time(member) else {
            continue;
        };
        if cursor.is_some_and(|(_, time)| at < time || (at == time && !past_cursor)) {
            continue;
        }
        let key = (at, position);
        if selected.len() < limit {
            selected.insert(key, member);
        } else if selected
            .last_key_value()
            .is_some_and(|(last, _)| key < *last)
        {
            selected.pop_last();
            selected.insert(key, member);
        }
    }
    selected.into_values().collect()
}

/// The forum's HTTP contract.
pub fn http() -> transport_http::Contract {
    transport_http::Contract::new("/api")
        .expose([
            "/setup/register-admin",
            "/auth/login",
            "/auth/logout",
            "/auth/me",
            "/auth/resolve",
            "/auth/changePassword",
            "/bookmarks/save",
            "/bookmarks/unsave",
            "/bookmarks/list",
            "/bookmarks/isSaved",
            "/categories/create",
            "/categories/delete",
            "/categories/assign",
            "/categories/unassign",
            "/categories/list",
            "/categories/items",
            "/categories/forItem",
            "/threads/get",
            "/threads/latest",
            "/threads/activity",
            "/forum",
            "/links/backlinks",
            "/links/forward",
            "/trash/trash",
            "/trash/restore",
            "/trash/purge",
            "/trash/list",
            "/trash/isTrashed",
            "/moderation/posts/get",
            "/locks/lock",
            "/locks/unlock",
            "/locks/list",
            "/locks/isLocked",
            "/flags/raise",
            "/flags/uphold",
            "/flags/dismiss",
            "/flags/open",
            "/flags/forTarget",
            "/notifications/list",
            "/notifications/inbox",
            "/notifications/unreadCount",
            "/notifications/markRead",
            "/notifications/markAllRead",
            "/notifications/dismiss",
            "/pins/pin",
            "/pins/unpin",
            "/pins/setPriority",
            "/pins/forScope",
            "/pins/isPinned",
            "/posts/get",
            "/posts/byAuthor",
            "/posts/edit",
            "/posts/delete",
            "/profiles/get",
            "/profiles/setDisplayName",
            "/profiles/setBio",
            "/profiles/setAvatar",
            "/users/search",
            "/users/resolve",
            "/reactions/add",
            "/reactions/remove",
            "/reactions/forTarget",
            "/resolutions/accept",
            "/resolutions/clear",
            "/resolutions/get",
            "/resolutions/isResolved",
            "/revisions/list",
            "/revisions/get",
            "/revisions/latest",
            "/moderation/revisions/list",
            "/moderation/revisions/get",
            "/moderation/revisions/latest",
            "/roles/define",
            "/roles/grant",
            "/roles/revoke",
            "/roles/forUser",
            "/roles/can",
            "/roles/get",
            "/roles/list",
            "/subscriptions/subscribe",
            "/subscriptions/unsubscribe",
            "/subscriptions/mine",
            "/subscriptions/isSubscribed",
            "/subscriptions/subscribers",
            "/tags/create",
            "/tags/add",
            "/tags/remove",
            "/tags/targets",
            "/tags/targetsByName",
            "/tags/forTarget",
            "/tags/list",
            "/threads/create",
            "/threads/reply",
            "/threads/forItem",
            "/unread/list",
            "/unread/count",
            "/unread/markSeen",
            "/unread/markAllSeen",
        ])
        .session(transport_http::SessionCookie {
            name: "__Host-forum",
            input: "session",
            issue: "login",
            token: "session",
            expiry: "expiresAt",
            clear: &["logout", "changePassword"],
        })
        .status("InvalidEmail", 400)
        .status("PasswordInvalidLength", 400)
        .status("UsernameInvalidChars", 400)
        .status("UsernameInvalidLength", 400)
        .status("InvalidCredentials", 401)
        .status("NoOpenFlags", 404)
}

#[cfg(test)]
#[path = "../tests/wire_replay/mod.rs"]
mod wire_replay;
