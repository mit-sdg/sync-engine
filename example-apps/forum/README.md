# forum

`forum` ports Commons' forum identity and access concepts: Hosting,
Authenticating, Sessioning, Profiling, and Roling. The build script reads
[the forum specifications](app/concepts/) and generates the
action and query traits implemented by this crate.

The generated `App` runs the forum compositions in memory. Supply a secure entropy source to `App::start` for account and session actions.

## Read the forum identity

```rust
use engine::{Failure, Fault, Store};
use forum::hosting::{Actions, Hosting, Queries, State};

fn main() -> Result<(), Failure<Fault>> {
    let mut store = Store::new().map_err(Failure::Fault)?;
    let state = State::new(&mut store).map_err(Failure::Fault)?;
    store.startup(0, 0, |flow| {
        Hosting.ensure_forum(&mut state.tx(flow)?);
        Ok(())
    })?;
    let forum = store.read(0, |flow| {
        Ok(Hosting.forum(&state.read_tx(flow)?))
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

The `linkedPosts` computation decodes `[[Origin.Name~17]]` references in source order.
The compositions retain current posts and pass the resulting sequence to `Linking.setLinks`.
Repeated links keep their positions.

### Formatting and fixture replay

`pulldown-cmark` renders CommonMark with tables, strikethrough, and task lists,
the available extensions that match Commons' `marked` configuration. Soft
breaks stay as newlines. Formatting links `@handle` text to `/u/handle`.

`ammonia` sanitizes the HTML with the tag allowlist from Commons'
`sanitize-html` 2.17.6 defaults. Only anchors keep attributes (`href`, `name`,
`target`), and only nonempty values. Links allow `http`, `https`, `ftp`,
`mailto`, `tel`, and relative URLs (including `//host` and fragments). No
`rel` is added. Images, task checkboxes, and strikethrough tags are stripped;
so are code language classes and table alignment. Allowed raw HTML survives,
rather than being displayed as escaped text as in the old Rust renderer.

The current Commons fixture renderings match byte-for-byte. For new fixtures,
these differences from Commons' `marked` 18.0.6 and `sanitize-html` are known:

- **Autolinks:** Bare `https://…`, `www.…`, and email addresses stay as text;
  angle-bracket autolinks and explicit Markdown links work in both.
- **Markdown output:** Tables have different line breaks; a header-only
  table also has an empty `tbody` in Rust. Stripped task markers leave
  newlines rather than spaces. Nested lists can introduce extra newlines.
  Rust can trim leading and trailing paragraph spaces that Commons keeps.
  Empty code blocks and code blocks without a final source newline can lack
  the final newline that Commons adds.
- **HTML output:** Rust emits `<br>` and `<hr>` instead of `<br />` and
  `<hr />`, adds a newline after Markdown hard breaks, and emits `<wbr>`
  instead of `<wbr></wbr>`. It serializes nonbreaking spaces as `&nbsp;`
  and normalizes carriage returns in parsed HTML to line feeds. Its HTML5
  parser can insert a missing `tbody`, discard an initial newline inside
  raw `<pre>`, and remove contents of foreign elements and templates that
  Commons' sanitizer may keep.
- **Link destinations:** Some URL characters, such as a Markdown link's
  decoded `&quot;`, are percent-encoded rather than HTML-escaped. Ammonia can
  also drop malformed URLs such as `https://` that pass Commons' scheme check.
- **Mentions:** Rust works on parsed Markdown text. It leaves Markdown link
  labels, destinations, image text, and all forms of code untouched.
  Commons rewrites source before parsing, so it can rewrite those locations
  (except for code matched by its backtick pattern) and raw HTML attributes.
  Rust can link an escaped or entity-encoded `@` that Commons does not link.
  A mention inside raw `<a>` text can still split the surrounding anchor;
  unlike Commons, Rust does not rewrite its raw `href`.

## Password verifiers

RustCrypto's `scrypt` keeps Commons' scrypt work factor and provides a
standard PHC verifier format and constant-time verification. Authenticating
stores verifiers and fresh salts, not passwords. The PHC strings are not
Commons' storage format. The user resolution request tries an app wire identity before looking up the username.

## Engagement

Notifying keeps inboxes, Subscribing follows targets, and Tracking records
what each reader has seen. Reacting and Bookmarking record named reactions
and private saved lists. Mailing queues rendered messages in memory; it
does not deliver them. Where Commons used sequence counters, these ports
use allocation order within each concept's own set to order query results.

## TypeScript client

[client.ts](client.ts) is generated from the forum's request registry and
`forum::http()`. For a same-origin page, use
`createClient().requests["/auth/me"]({})` to read the signed-in user. The
request sends the session cookie with the browser's normal credentials.

Refresh it with `UPDATE_EXPECTED=1 cargo test -p forum --test client`.

## Test

Run `cargo test -p forum` to exercise the concepts through their
generated traits. See the [engine README](../../crates/engine/README.md) for flows
and the [forum port plan](../../notes/engine/forum-port.md) for scope.
