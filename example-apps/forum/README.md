# forum

`forum` ports Commons' forum identity and access concepts: Hosting,
Authenticating, Sessioning, Profiling, and Roling. The build script reads
[the forum specifications](app/concepts/) and generates the
action and query traits implemented by this crate.

The server runs the forum compositions with a file journal on Unix. When
embedding the generated `App`, supply a secure entropy source for account
and session actions. Pass a journal to keep state across runs.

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
and private saved lists. Where Commons used sequence counters, these ports
use allocation order within each concept's own set to order query results.

## Mail and session expiry

The server runs two in-process drivers. Timing removes sessions at expiry
and delivers jobs missed during downtime when the server restarts. Session
checks reject expired tokens even before their jobs run.

Mailing records rendered messages in the journal. The driver uses eight
senders by default. Each sender claims one message at a time. Failed or
interrupted attempts are eligible for retry after a minute.
The file provider writes one JSON file per delivery key and records every
attempt in `attempts`. Keys include the store ID, message ID, and enqueue
generation. Deliveries are files on the server. To use another provider,
implement `MailProvider` and pass it to `forum::drivers::mail`. Providers are
shared across senders and receive a 10-second I/O deadline for each send.
Use `forum::drivers::mail_with_senders` to choose the number of senders in Rust.
The file provider holds the spool lock for its lifetime.

The Mailing schema changed with the addition of delivery stages and
generations. A journal created with the previous schema requires a
migration before it can be opened with this version.

## Serve the forum

Choose a data directory on local disk. Its parent must already exist and
be writable by the server account. Provision a store on its first start.

```sh
FORUM_DATA_DIR=./forum-data FORUM_CREATE_STORE=1 cargo run -p forum --bin serve
```

The server creates a missing directory with owner-only permissions. For a
directory you create yourself, give the server account ownership and set
mode `0700`. Omit the creation setting on subsequent starts.

```sh
FORUM_DATA_DIR=./forum-data cargo run -p forum --bin serve
```

Startup reports the store directory and whether it created a store or
loaded one through a given sequence. A missing or empty data directory
requires the creation setting.

```sh
curl --json '{}' http://localhost:8080/api/forum
```

On a fresh server this returns `{"forum":"Hosting.Forums~1"}`. A writing
flow is synced before its answer is sent. A journal I/O failure stops the
writer and exits the server with an error. An encoding failure faults the
flow and rolls back its changes. SIGINT and SIGTERM stop the
listener and drain the writer. For temporary development state, unset
`FORUM_DATA_DIR` and set `FORUM_IN_MEMORY=1`. This mode logs a warning at
startup and loses its state on exit.

| Environment variable | Default | Meaning |
| --- | --- | --- |
| `FORUM_DATA_DIR` | Required for persistence | Local data directory |
| `FORUM_CREATE_STORE` | Unset | Set to `1` when provisioning a store |
| `FORUM_MAIL_DIR` | `mail` in the store directory, or a fresh private temporary directory in memory mode | Directory for the file mail provider. Its parent must exist. Memory mode requires a fresh directory |
| `FORUM_IN_MEMORY` | Unset | Set to `1` to run with temporary state and no data directory |
| `FORUM_SNAPSHOT_LOG_BYTES` | `64000000` | Snapshot threshold in committed log bytes since the last snapshot. Must be positive |
| `FORUM_BIND` | `127.0.0.1:8080` | Socket address to listen on |
| `FORUM_PUBLIC_ORIGIN` | `http://localhost:8080` | Browser-facing origin used for origin checks and notification links |
| `FORUM_ALLOWED_ORIGINS` | Empty | Comma-separated additional browser origins. A distinct origin enables cross-origin credentials and `SameSite=None` cookies |
| `FORUM_BODY_LIMIT` | `1048576` | Maximum request body in bytes |
| `FORUM_CONNECTION_LIMIT` | `128` | Maximum admitted HTTP connections, including idle keep-alive connections |
| `FORUM_HEADER_TIMEOUT_MS` | `5000` | Request header deadline and keep-alive idle timeout in milliseconds |
| `FORUM_BODY_TIMEOUT_MS` | `10000` | Deadline to read the body in milliseconds |
| `FORUM_QUEUE_TIMEOUT_MS` | `30000` | Deadline for a worker to claim a queued request in milliseconds |
| `FORUM_RESPONSE_TIMEOUT_MS` | `30000` | Deadline to write a response to the socket in milliseconds |
| `FORUM_QUEUE_SIZE` | `64` | Maximum queued requests per read or write queue |
| `FORUM_READER_THREADS` | Available cores minus one, minimum one | Number of threads serving read-only requests. Must be positive |
| `FORUM_COMMIT_BATCH_WRITES` | `64` | Maximum writes per HTTP journal batch |
| `FORUM_COMMIT_BATCH_MS` | `10` | Oldest write age that triggers a journal sync between flows, in milliseconds |
| `FORUM_REQUEST_KEY_RETENTION_MS` | `86400000` | Request key retention in milliseconds |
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
The cookie expires with the session. The forum starts with a one-day
session lifetime.

`POST /api/users/search` returns up to ten matches by case-insensitive
display-name prefix. `POST /api/users/resolve` accepts an exact username or
a user identity.

Moderators use `POST /api/flags/uphold` or `POST /api/flags/dismiss` with a
target to settle its open flags. `POST /api/flags/forTarget` returns each
flag's `stage`.

The forum uses the transport's status convention with these overrides.

| Code | Status | Reason |
| --- | --- | --- |
| `InvalidBody` | 400 | The registration email is malformed |
| `PasswordInvalidLength` | 400 | The supplied password length is invalid |
| `UsernameInvalidChars` | 400 | The supplied username contains invalid characters |
| `UsernameInvalidLength` | 400 | The supplied username length is invalid |
| `InvalidCredentials` | 401 | The credentials supplied for login or a password change failed verification |
| `NoOpenFlags` | 404 | The target has no open flags |

### Snapshots, backups, and restores

The server checks the log size about once a second and requests a snapshot
when the committed log reaches the threshold or the oldest unsnapshotted
commit is at least 24 hours old. The writer takes it between flows and
the server logs the full checkpoint pause in milliseconds. A busy queue
can delay the snapshot. The journal keeps the previous
generation for recovery.

Stop the server and wait for the process to exit before copying. Back up the
journal and mail directory together from that stopped point. Run these
commands from the repository root with `./forum-data` as the store,
`./forum-data/mail` as the default spool, and `./forum-backup` as a fresh
destination. For a custom spool, set `FORUM_MAIL_DIR` to the same path the
server used. The backup stores the spool as `mail`.

```sh
(
  set -eu
  umask 077
  journal_files() (
    cd "$1"
    for file in log-* snap-*; do
      case "${file#*-}" in
        ''|*[!0-9]*) continue ;;
      esac
      if [ -f "$file" ]; then
        printf '%s\n' "$file"
      fi
    done
  )
  report=$(cargo run -q -p persistence -- verify ./forum-data)
  expected=$(printf '%s\n' "$report" | sed -n '1s/^Recoverable through sequence //p')
  case "$expected" in
    ''|*[!0-9]*) exit 1 ;;
  esac
  files=$(journal_files ./forum-data)
  mkdir -m 700 ./forum-backup
  for file in $files; do
    cp "./forum-data/$file" "./forum-backup/$file"
  done
  cp -R "${FORUM_MAIL_DIR:-./forum-data/mail}" ./forum-backup/mail
  report=$(cargo run -q -p persistence -- verify ./forum-backup --expect "$expected")
  sequence=$(printf '%s\n' "$report" | sed -n '1s/^Recoverable through sequence //p')
  case "$sequence" in
    ''|*[!0-9]*) exit 1 ;;
  esac
  printf '%s\n' "$sequence" > ./forum-backup/SEQUENCE
  sync
  printf 'Backup complete through sequence %s\n' "$sequence"
)
```

Keep the backup private. It contains user data, password verifiers, session
token hashes, and rendered mail. Pre-upgrade generations may contain
plaintext session tokens.

Stop the old server and wait for it to exit before starting the replacement.
Restore the journal and mail directory together from the same stopped
backup, into a fresh directory on local disk owned by the server account.
Verify the restored journal against the sequence saved with the backup.

Restoring an older backup allows the journal to reuse identities issued
after the backup point. A provider can discard a new message if its reused
key is still inside the provider's deduplication window. Mail sent after the
backup point may be sent again. When these effects matter, start the restored
store against a fresh provider account or configure a fresh file spool.

```sh
(
  set -eu
  umask 077
  sequence=$(cat ./forum-backup/SEQUENCE)
  mkdir -m 700 ./forum-restored
  for file in ./forum-backup/log-* ./forum-backup/snap-*; do
    name=${file##*/}
    case "${name#*-}" in
      ''|*[!0-9]*) continue ;;
    esac
    if [ -f "$file" ]; then
      cp "$file" ./forum-restored/
    fi
  done
  cp -R ./forum-backup/mail ./forum-restored/mail
  cargo run -q -p persistence -- verify ./forum-restored --expect "$sequence"
  FORUM_DATA_DIR=./forum-restored FORUM_MAIL_DIR=./forum-restored/mail \
    cargo run -p forum --bin serve
)
```

Check `GET /health/ready` for HTTP 200, then read an expected post or
thread through the API. To inspect a retained point in time, run
`cargo run -q -p persistence -- dump ./forum-backup --until <seq>`
with a sequence from that backup. This prints JSON for inspection.

### Deployment

Run the server under a supervisor. With systemd, use `Restart=on-failure`
and set `TimeoutStopSec` long enough for the writer to drain after SIGTERM.
The example below gives the writer 90 seconds to drain.

```ini
[Service]
ExecStart=/srv/forum/serve
Environment=FORUM_DATA_DIR=/srv/forum/data
Restart=on-failure
TimeoutStopSec=90s
```

Back up and verify the store before deploying a schema change. Stop the old
server and wait for it to exit before starting the new one. Check
`GET /health/ready` after starting. Startup replays durable changes and
checks the application's promises before readiness. Check the journal
format before upgrading a binary. Recreate stores in earlier formats before upgrading to format version 6.
See the [journal format](../../crates/persistence/FORMAT.md).

The server accepts additive stored schema changes such as a new set,
optional field, classification value, or identity origin, and renames covered
by declared aliases. Added unique keys are checked against the restored state.
It checkpoints a changed schema before serving requests.
The old binary refuses the newer schema. To roll back after that checkpoint,
restore the pre-deploy backup and start the old binary against the restored
directory. The restored store contains writes through the backup's sequence.

- For a lock error, find the other server using the directory and wait for it
  to stop. The operating system releases the lock on exit.
- For permissions or disk errors, fix access or storage and restart.
- For a pending reaction that fails to decode, use the compatible binary to
  drain it before deploying.
- Stray files such as `log-5.bak` cause startup to refuse the directory. Move
  them outside the data directory and retry.
- For corruption or promise errors, preserve the directory and diagnostic.
  A verified backup can be restored into a fresh directory.

### Recover from a damaged log record

The diagnostic for a damaged middle record gives the log file, byte offset,
and sequence. Stop the server and work on a private copy of the whole data directory.
Keep the original for retrying.

If the damage is at or before the newest snapshot, try recovering from
that snapshot first. Move the older generation out of the copy. Keep the
newest `snap-N` and the log segments starting with `log-(N+1)`. Verify the
copy with `verify --expect N` (use the last known good sequence if it is
higher). For example, with `snap-2`, `log-3`, `snap-4`, and `log-5`,
damage at sequence 3 is covered by `snap-4`. Move out `snap-2` and
`log-3`. If `log-5` is intact through sequence 6, the recovered store
includes sequence 6.

If no valid snapshot covers the damage, start with a fresh copy. The
following steps discard the damaged record and everything after it.

1. Set `log` to the named log file **in the copy** and `offset` to the reported
   byte offset. Cut the file with `truncate -s "$offset" "$log"`.
2. Move every later log segment and every snapshot at or after the damaged
   sequence out of the copy. Keep the earlier files in place. If the cut
   emptied a schema-transition segment, move that segment out as well.
   If verification then reports a snapshot with a missing successor,
   move that snapshot out and verify again against the same sequence.
3. Verify the copy with `cargo run -q -p persistence -- verify ./forum-repair --expect "$last_good"`,
   where `last_good` is the damaged sequence minus one and `./forum-repair`
   is the copy. Confirm the reported sequence equals `last_good`. If
   verification fails, restore a verified backup.
4. Start the server against the repaired directory. Check readiness and
   confirm an expected post or thread through the API.

### Reverse proxy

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

Send an optional `limit` to `/threads/latest`, `/threads/activity`, or
`/notifications/inbox` to bound the number of rows returned. To continue a
latest feed or inbox, send the last row's `conversation` or `notification`
as `after`. A short page ends the list. An unknown cursor or a zero limit
returns an empty list. The activity feed returns the most recently active
threads and accepts only `limit`. Omit both inputs to read the full list.

## TypeScript client

[client.ts](client.ts) is generated from the forum's request registry and
`forum::http()`. For a same-origin page, use
`createClient().requests["/auth/me"]({})` to read the signed-in user. The
request sends the session cookie with the browser's normal credentials.

Refresh it with `UPDATE_EXPECTED=1 cargo test -p forum --test client`.

## Test

Run `cargo test -p forum` to exercise the concepts and replay the 411 Commons
fixture steps. The HTTP replay uses a file journal and restarts the server
at reproducibly selected steps. It sends 370 requests over HTTP and runs 23 setup
steps and 18 direct concept steps on the same writer. It checks HTTP statuses,
error envelopes and declared answer shapes, and retains one known Commons
fixture discrepancy. Named
missing-session steps expect `401 Unauthorized` where Commons recorded
`INVALID_INPUT`. A separate session test carries the cookie across a failed
password change, an authenticated read, and a successful password change.
See the [engine README](../../crates/engine/README.md) for flows and the
[forum port plan](../../notes/engine/forum-port.md) for scope.

Run the binary crash tests with `cargo test -p forum --test file_server`.
The default run uses 30 SIGKILL rounds while concurrent clients create
threads, reply, react, and sign in. A 3,000-byte snapshot threshold exercises
publication and pruning. The test restores live backups taken under load,
including backups with snapshots. Each replacement server must reach
readiness. The test checks acknowledged responses through the API, counts
their effects, and checks whether interrupted requests took effect in full.
It checks the acknowledged responses again after the last restart. The operating system's
page cache survives `SIGKILL`, so this test cannot detect a missing `fsync`.
The persistence crash-disk tests exercise syncing. Use this command for the
300-round soak.

```sh
cargo test --release -p forum --test file_server acknowledged_writes_survive_300_kills -- --ignored --nocapture
```

### Stored schema upgrades

Before upgrading a store, stop the running forum and check the migration
with the new binary.

```sh
serve verify --migrate /path/to/store
```

Verification runs the declared steps and checks the resulting state. It
prints row counts for each block and stage before and after the upgrade.
Starting the new binary with `FORUM_DATA_DIR` set to that directory
publishes the migration as a single durable checkpoint before startup and
mail delivery. The file journal keeps an independent rollback copy at
`before-migration-<sequence>` inside the data directory. To roll back,
stop the upgraded forum and start the old binary against that copy.
The copy contains the state through the last sequence before migration.
The operator can remove it after the rollback window closes.

Schema 0006 stores only SHA-256 hashes of session tokens. Existing tokens
keep working until expiry or logout. Pre-upgrade journal generations,
rollback copies, and backups can still contain those tokens in plaintext.
Keep those files protected and retire the old copies when they are no
longer needed.

When the stored schema changes, write the next history file using the
new build, add it to the forum's migration history, and run its history
test. Declare a Rust step for a change that the additive rule refuses.
Migration authors must write pure steps. Use the supplied rows and
`Migration::now()` for time. Clocks, randomness, files, and other
external state or effects make retries unsafe.

```sh
cargo run -p forum --bin serve -- schema example-apps/forum/schema/0007.json
cargo test -p forum schema_history_is_current
```

### Persistence measurements

Release build on an Intel Xeon E5-2699 v4 with an ext4 data directory.
The store had 256 threads and 1,000,000 change sets in a 249,951,483-byte
log. The synthetic history alternated two actual profile edits through
the journal. The startup measurement used a warm filesystem cache and
replayed the log from creation. The test allows five seconds to readiness.

| Measurement | Result |
| --- | --- |
| Server launch to HTTP readiness | 2.87 s |
| Snapshot file size | 295,109 bytes |
| Checkpoint writer pause | 123.65 ms |
| Journal append and sync, median | 4.80 ms |
| Journal append and sync, p95 | 8.27 ms |
| Journal append and sync, p99 | 17.54 ms |
| Journal append and sync, maximum | 108.89 ms |

The latency sample covers 1,000 writing flows sent by four concurrent
HTTP clients. The recorded run batched fixture-generation flushes and
synced the finished log before timing startup. The server's recovery,
snapshot, and latency measurements used normal disk syncs.

```sh
cargo test --release -p forum --test file_server release_scale -- --ignored --nocapture
```

The test command syncs each synthetic append and can spend most of its
runtime building the fixture.
