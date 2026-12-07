use crate::{
    self as f,
    generated::{App, Concepts},
};
use engine::{
    Failure, Reply, Time,
    wire::{Value, Wire},
};

use super::support::reply;

pub(super) fn concepts() -> Concepts {
    Concepts {
        computing: f::Computing::new("https://commons.example".into(), None),
        authenticating: f::authenticating::Authenticating,
        bookmarking: f::bookmarking::Bookmarking,
        categorizing: f::categorizing::Categorizing,
        conversing: f::conversing::Conversing,
        flagging: f::flagging::Flagging,
        formatting: f::formatting::Formatting,
        hosting: f::hosting::Hosting,
        linking: f::linking::Linking,
        locking: f::locking::Locking,
        mailing: f::mailing::Mailing,
        notifying: f::notifying::Notifying,
        pinning: f::pinning::Pinning,
        posting: f::posting::Posting,
        profiling: f::profiling::Profiling,
        reacting: f::reacting::Reacting,
        resolving: f::resolving::Resolving,
        revising: f::revising::Revising,
        roling: f::roling::Roling,
        sessioning: f::sessioning::Sessioning,
        subscribing: f::subscribing::Subscribing,
        tagging: f::tagging::Tagging,
        tracking: f::tracking::Tracking,
        trashing: f::trashing::Trashing,
    }
}

fn field(name: &str, value: Value) -> Value {
    Value::Object(vec![(name.into(), value)])
}

pub(super) fn execute(
    app: &mut App,
    target: &str,
    now: u64,
    seed: u64,
    body: &Value,
) -> Result<Value, String> {
    let wire = app.wire().clone();
    macro_rules! input {
        ($name:literal) => {
            body.required_field($name)
                .and_then(|value| Wire::decode(value, &wire))
                .map_err(|_| "BadInput")?
        };
    }
    macro_rules! column {
        ($name:literal, $value:expr) => {
            field($name, $value.encode(&wire))
        };
    }
    macro_rules! rows {
        ($values:expr, |$row:ident| $body:expr) => {
            Value::List($values.into_iter().map(|$row| $body).collect())
        };
    }
    macro_rules! row {
        ($($name:literal: $value:expr),+ $(,)?) => {
            Value::Object(vec![$(($name.into(), $value.encode(&wire))),+])
        };
    }
    let result = app.without_reactions(now, seed, |d| {
        Ok(match target {
            "register-user" => {
                let email: f::authenticating::values::Email = input!("email");
                let user = d.authenticating.register(input!("username"), input!("password"), email.clone())?;
                d.profiling.create_profile(user, input!("displayName"), email)?;
                column!("user", user)
            }
            "Trashing.trash" => column!("item", d.trashing.trash(
                input!("item"),
                input!("by"),
                Time(now),
            )?),
            "Locking.lock" => column!("target", d.locking.lock(
                input!("target"),
                Time(now),
            )?),
            "Profiling._getProfile" => rows!(
                d.profiling.get_profile(input!("user")),
                |profile| column!("profile", profile)
            ),
            "Authenticating._search" => rows!(
                d.authenticating.search(input!("query")),
                |account| row!("user": account.user, "username": account.username)
            ),
            "Reacting._countByKind" => rows!(
                d.reacting.count_by_kind(input!("target")),
                |entry| row!("kind": entry.kind, "count": entry.count)
            ),
            "Reacting._hasReacted" => column!("hasReacted", d.reacting.has_reacted(
                input!("user"),
                input!("target"),
                input!("kind"),
            )?),
            "Reacting._getReactionsByUser" => rows!(
                d.reacting.get_reactions_by_user(input!("user")),
                |entry| row!("reaction": entry.reaction, "target": entry.target, "kind": entry.kind)
            ),
            "Bookmarking._getSaved" => rows!(
                d.bookmarking.get_saved(input!("user")),
                |entry| row!("item": entry.item, "savedAt": entry.saved_at)
            ),
            "Revising._getLatest" => rows!(
                d.revising.get_latest(input!("item")),
                |entry| row!("revision": entry.revision, "number": entry.number, "content": entry.content, "savedAt": entry.saved_at)
            ),
            "Posting._getByAuthor" => rows!(
                d.posting.get_by_author(input!("author")),
                |post| column!("post", post)
            ),
            "Formatting._getRendered" => rows!(
                d.formatting.get_rendered(input!("target")),
                |rendered| column!("rendered", rendered)
            ),
            "Linking._getLinks" => rows!(
                d.linking.get_links(input!("source")),
                |target| column!("target", target)
            ),
            "Tagging.deleteTag" => {
                let tag = input!("tag");
                d.tagging.delete_tag(tag)?;
                column!("tag", tag)
            }
            "Pinning._getPinned" => rows!(
                d.pinning.get_pinned(input!("scope")),
                |pin| row!("item": pin.item, "priority": pin.priority)
            ),
            "Tracking._getUnread" => rows!(
                d.tracking.get_unread(
                    input!("user"),
                    input!("scope"),
                ),
                |item| column!("item", item)
            ),
            "Linking._getBacklinks" => rows!(
                d.linking.get_backlinks(input!("target")),
                |source| column!("source", source)
            ),
            "Conversing._getThread" => rows!(
                d.conversing.get_thread(input!("conversation")),
                |entry| row!("node": entry.node, "item": entry.item, "parent": entry.parent, "depth": entry.depth)
            ),
            _ => return Err("UnknownDirectOperation"),

        })
    });
    match result {
        Ok(answer) => Ok(answer),
        Err(Failure::Refused(code)) => reply(Reply::Failed(code)),
        Err(Failure::Fault(fault)) => Err(format!("direct call fault: {fault}")),
    }
}
