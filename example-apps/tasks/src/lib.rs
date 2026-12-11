//! Tasks concepts and their generated interfaces.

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
pub mod drivers;
pub mod flagging;
pub mod mailing;
pub mod profiling;
pub mod sessioning;
pub mod tagging;
pub mod tasking;
pub mod timing;

mod computing;
use computing::Computing;
mod migrations;
mod values;

pub mod generated {
    include!(concat!(env!("OUT_DIR"), "/app.rs"));
}

/// Starts the in-memory task board.
pub fn start(
    now: u64,
    seed: u64,
    entropy: impl FnMut(&mut [u8]) -> Result<(), engine::EntropyUnavailable> + Send + Sync + 'static,
) -> Result<generated::App, engine::Fault> {
    start_with_journal(now, seed, entropy, None)
}

/// Starts the tasks app with an optional durable journal.
pub fn start_with_journal(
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
        concepts(),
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

fn concepts() -> generated::Concepts {
    generated::Concepts {
        computing: computing::Computing,
        authenticating: authenticating::Authenticating,
        bookmarking: bookmarking::Bookmarking,
        flagging: flagging::Flagging,
        mailing: mailing::Mailing,
        profiling: profiling::Profiling,
        sessioning: sessioning::Sessioning,
        tagging: tagging::Tagging,
        tasking: tasking::Tasking,
        timing: timing::Timing,
    }
}

/// Rebuilds a snapshot under the tasks app's current schema.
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
        block: "tasks".into(),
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

/// The task board’s HTTP contract.
pub fn http() -> transport_http::Contract {
    transport_http::Contract::new("/api")
        .expose([
            "/auth/register",
            "/auth/login",
            "/auth/logout",
            "/auth/me",
            "/auth/setEmail",
            "/tags/create",
            "/tags/add",
            "/tags/remove",
            "/tags/forTask",
            "/tags/tasks",
            "/bookmarks/save",
            "/bookmarks/unsave",
            "/bookmarks/list",
            "/flags/raise",
            "/flags/uphold",
            "/flags/dismiss",
            "/flags/open",
            "/tasks/add",
            "/tasks/assign",
            "/tasks/finish",
            "/tasks/cancel",
            "/tasks/moveBefore",
            "/tasks/get",
            "/tasks/list",
        ])
        .session(transport_http::SessionCookie {
            name: "__Host-tasks",
            input: "session",
            issue: "login",
            token: "session",
            expiry: "expiresAt",
            clear: &["logout"],
        })
        .status("InvalidEmail", 400)
        .status("PasswordInvalidLength", 400)
        .status("UsernameInvalidChars", 400)
        .status("UsernameInvalidLength", 400)
        .status("InvalidCredentials", 401)
        .status("NoOpenFlags", 404)
}
