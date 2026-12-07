# forum

`forum` ports Commons' forum identity and access concepts: Hosting,
Authenticating, Sessioning, Profiling, and Roling. The build script reads
[the forum specifications](../../apps/forum/concepts/) and generates the
action and query traits implemented by this crate.

This is an in-memory application crate, not a server. It does not yet run
forum compositions or replay the HTTP fixtures. A caller must supply a
secure entropy source via `Store::with_entropy` before registering users,
changing passwords, or starting sessions.

## Read the forum identity

```rust
use engine::{Failure, Fault, Store};
use forum::hosting::{Hosting, Queries};

fn main() -> Result<(), Failure<Fault>> {
    let mut store = Store::new().map_err(Failure::Fault)?;
    let (state, hosting) = Hosting::install(&mut store).map_err(Failure::Fault)?;
    let forum = store.flow(0, 0, |flow| {
        Ok(hosting.forum(&state.read_tx(flow)?))
    })?;
    println!("Forum: {forum:?}");
    Ok(())
}
```

This prints the forum identity created by startup. Calling `ensure_forum`
again on that state leaves the same identity in place. Role policy can
bind that identity as a Roling context or a Pinning scope.

## Moderation and organization

Flagging records reports and their stages; Locking records holds; Pinning
orders a scope's pins by priority. Tagging catalogs and applies tags,
Categorizing assigns an item to at most one category, and Resolving records
a question's accepted answer. These concepts store typed identities without
checking their owners' state. Callers must also check owned action inputs
such as tags and categories for membership before calling the raw traits.

## Content concepts

Posting, Conversing, Trashing, Revising, Formatting, and Linking store
posts, threads, trash records, revision history, renderings, and links.

Formatting renders paragraphs, standalone mentions, single-backtick spans,
and fenced code without adding dependencies. It escapes raw HTML rather than
passing it through Commons' sanitizer. It does not implement the rest of
Commons' Markdown support, such as headings, emphasis, and lists.

For `Linking::new`, supply a `WireCx` with the target origins registered and
bound to `linking::Target`. `setLinksFrom` reads `[[origin/number]]` references
of that kind, preserves repeats, and ignores other bracketed text. It checks
the identity kind, not whether the target is still present.

## Password verifiers

RustCrypto's `scrypt` keeps Commons' scrypt work factor and provides a
standard PHC verifier format and constant-time verification. Authenticating
stores verifiers and fresh salts, not passwords. The PHC strings are not
Commons' storage format. For textual user lookups, pass the application's
`WireCx` with the user origins registered and the `UserId` kind bound.

## Engagement

Notifying keeps inboxes, Subscribing follows targets, and Tracking records
what each reader has seen. Reacting and Bookmarking record named reactions
and private saved lists. Mailing queues rendered messages in memory; it
does not deliver them. Where Commons used sequence counters, these ports
use allocation order within each concept's own set to order query results.

## Test

Run `cargo test -p forum` to exercise the concepts through their
generated traits. See the [engine README](../engine/README.md) for flows
and the [forum port plan](../../notes/engine/forum-port.md) for scope.
