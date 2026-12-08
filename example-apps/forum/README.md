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

## Serve the forum

```sh
cargo run -p forum --bin serve
```

```sh
curl --json '{}' http://localhost:8080/api/forum
```

On a fresh server this returns `{"forum":"Hosting.Forums~1"}`. The forum
keeps its state in memory. SIGINT and SIGTERM stop the listener and drain
the writer. Fatal errors exit with a failure code after a bounded attempt to
write the diagnostic to stderr.

| Environment variable | Default | Meaning |
| --- | --- | --- |
| `FORUM_BIND` | `127.0.0.1:8080` | Socket address to listen on |
| `FORUM_PUBLIC_ORIGIN` | `http://localhost:8080` | Browser-facing origin used for origin checks and notification links |
| `FORUM_ALLOWED_ORIGINS` | Empty | Comma-separated additional browser origins. A distinct origin enables cross-origin credentials and `SameSite=None` cookies |
| `FORUM_BODY_LIMIT` | `1048576` | Maximum request body in bytes |
| `FORUM_CONNECTION_LIMIT` | `128` | Maximum admitted HTTP connections, including idle keep-alive connections |
| `FORUM_HEADER_TIMEOUT_MS` | `5000` | Request header deadline and keep-alive idle timeout in milliseconds |
| `FORUM_BODY_TIMEOUT_MS` | `10000` | Deadline to read the body in milliseconds |
| `FORUM_QUEUE_TIMEOUT_MS` | `30000` | Deadline for the writer to claim a queued request in milliseconds |
| `FORUM_RESPONSE_TIMEOUT_MS` | `30000` | Deadline to write a response to the socket in milliseconds |
| `FORUM_QUEUE_SIZE` | `64` | Maximum number of queued requests |
| `FORUM_SETUP_VERIFIER` | Unset | Optional scrypt PHC verifier for the setup secret. Omit it to disable initial admin registration |

Use canonical HTTP or HTTPS origins with lowercase schemes and hostnames.
Omit the default port and the trailing slash. A port or hostname change
can require updating both the bind address and the public origin. With a setup verifier configured, send the matching `setupSecret`,
`username`, `password`, `displayName`, and `email` to
`POST /api/setup/register-admin` on the empty forum. The verifier uses
scrypt `ln=14,r=8,p=1`, a 16-byte salt, and a 32-byte output.

`POST /api/auth/login` sets the `__Host-forum` cookie using the issued
session and expiry. Use that cookie on authenticated requests. Logout and
password change clear it on success, a committed error, or `Unauthorized`.
The cookie expires with the session.

The forum uses the transport's status convention with these overrides.

| Code | Status | Reason |
| --- | --- | --- |
| `InvalidBody` | 400 | The registration email is malformed |
| `PasswordInvalidLength` | 400 | The supplied password length is invalid |
| `UsernameInvalidChars` | 400 | The supplied username contains invalid characters |
| `UsernameInvalidLength` | 400 | The supplied username length is invalid |
| `ValidationFailed` | 400 | The supplied flag resolution outcome is invalid |
| `InvalidCredentials` | 401 | The credentials supplied for login or a password change failed verification |
| `VerifierUnavailable` | 500 | The server failed to create a password verifier |

### Deployment

Deploy behind a TLS-terminating reverse proxy and keep the forum upstream
private. Preserve the incoming `Origin` header and set
`FORUM_PUBLIC_ORIGIN` to the exact browser-facing HTTPS origin, including
any non-default port and omitting the trailing slash.

Set deadlines in both directions. Bound client uploads and response writes,
and bound the wait for the upstream response. Close the upstream connection
if the downstream reader stalls. Keep the proxy's total upstream connection
budget, including keep-alive connections, below `FORUM_CONNECTION_LIMIT`.

Set the proxy's upstream keep-alive idle timeout shorter than
`FORUM_HEADER_TIMEOUT_MS`, which also controls how long the forum keeps
idle connections open. With the default 5-second timeout, use
`keepalive_timeout 4s;` in the nginx `upstream` block or put this transport
block inside Caddy's `reverse_proxy` block.

```caddyfile
transport http {
    keepalive 4s
}
```

If the proxy sends a POST as the server closes the connection, it returns
a 502 without retrying the request.

Disable automatic POST retries. Rate-limit sign-in at the proxy since password
verification runs on the same writer as other requests. In the release
build measured during review, a login took about 90 ms of writer time,
or roughly 11 logins per second with the writer otherwise idle.

Keep the upstream connection open for the answer. With Hyper's default
half-close behavior, a client that half-closes its write side after
sending gets no answer.

Feed and thread response sizes are currently unbounded. Bounding their size
requires changes to the forum compositions.

## TypeScript client

[client.ts](client.ts) is generated from the forum's request registry and
`forum::http()`. For a same-origin page, use
`createClient().requests["/auth/me"]({})` to read the signed-in user. The
request sends the session cookie with the browser's normal credentials.

Refresh it with `UPDATE_EXPECTED=1 cargo test -p forum --test client`.

## Test

Run `cargo test -p forum` to exercise the concepts and replay the 411 Commons
fixture steps. The replay sends 370 requests over HTTP and runs 23 setup
steps and 18 direct concept steps on the same writer. It checks HTTP statuses,
error envelopes and declared answer shapes, and retains one known Commons
fixture discrepancy. Named
missing-session steps expect `401 Unauthorized` where Commons recorded
`INVALID_INPUT`. A separate session test carries the cookie across a failed
password change, an authenticated read, and a successful password change.
See the [engine README](../../crates/engine/README.md) for flows and the
[forum port plan](../../notes/engine/forum-port.md) for scope.
