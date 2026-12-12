# `transport-http` reference

Use the [Rust contract](#contract-and-client_ts) to select requests,
[server settings](#settings) to configure a deployment and the
[TypeScript client](#typescript-client) to call the
[HTTP routes](#http-routes).

## Contract and `client_ts`

This [Tasks request](../README.md#registering-a-user) supplies the name,
address and fields in the examples.

```text
request register(username, password) at "/auth/register"
  user = Authenticating.register(username, password)
  answer (user)
```

In the Rust signatures, `A` is the app type, `tasks::generated::App`
for Tasks. It implements [`engine::Served`](../../engine/src/serving.rs).
`A::requests()` returns the request registry. Each entry holds a request
function, input and answer types, and error codes. `engine::Code` is
an alias for `&'static str`.

A [`Contract`](../src/contract.rs) selects requests for HTTP.
`new` starts with a base path and no routes, cookie or status overrides.
`expose` adds addresses. `session` sets or replaces the
[cookie binding](#sessioncookie). `status` overrides the
[HTTP status for an error code](#errors) across routes.

`expose`, `session` and `status` take ownership and return the contract.
The string arguments require a `'static` lifetime. `check` borrows the
contract and reports [validation errors](#paths-and-contracterror).

```rust
pub fn new(base: &'static str) -> Self
pub fn expose(self, addresses: impl IntoIterator<Item = &'static str>) -> Self
pub fn session(self, binding: SessionCookie) -> Self
pub fn status(self, code: Code, status: u16) -> Self
pub fn check<A: Served>(&self) -> Result<(), ContractError>
```

[`transport_http::client_ts`](../src/client.rs) checks the contract
against the registry and returns a self-contained TypeScript module
for the selected addresses. Only `serve` checks that you have
[assigned every address](#request-exposure).

```rust
pub fn client_ts<A: Served>(contract: &Contract) -> Result<String, ContractError>
```

The [Tasks snapshot test](../../../example-apps/tasks/tests/client.rs)
compares the generated string with [`client.ts`](../../../example-apps/tasks/client.ts).
To generate that string, pass the app type and borrow the contract.

```rust
let client = transport_http::client_ts::<tasks::generated::App>(&tasks::http())?;
```

### Paths and `ContractError`

The server removes one trailing slash from the base and one leading
slash from the address, then joins them with `/`. An empty base or `/`
puts routes at the root. The Tasks base `/api` gives `/api/auth/register`.

Use a nonempty address after removing the leading slash. A nonempty base
must begin with `/`. Both paths must parse unchanged as URI paths.
Use visible ASCII. The checker rejects a leading `//`, query strings,
fragments, backslashes and dot segments, including percent-encoded dots.
[`valid_path`](../src/contract.rs) lists the excluded characters.

`expose` takes addresses such as `/auth/login`. In a
[cookie binding](#sessioncookie), `issue` and `clear` take request names.
In Tasks, `issue` names `login`, which sets the cookie. The `clear` list
contains `logout`, which removes it.

`token` and `expiry` name fields in the issuing request's answer
(`session` and `expiresAt` in Tasks). `input` names the field the server
fills from the cookie on incoming requests (`session` in `me`).

`ContractError.0` holds a vector of `ContractIssue` values.
Use the variant to locate each problem.

| Variant | Cause |
| --- | --- |
| `BasePath` | The base fails the path checks. |
| `Address` | The address is empty after removing the leading slash or fails the path checks. |
| `UnknownRequest` | An exposed address is absent from the registry, or `issue` or `clear` names a request outside the exposed routes. |
| `DuplicateRequest` | The contract exposes the same known address twice. |
| `DuplicatePath` | Two addresses produce the same path, or the path matches a health check. |
| `CookieName` | The name fails the [cookie rules](#sessioncookie) or the server cannot build the header to clear the cookie. |
| `MissingInput` | No exposed request has the field named by `input`. |
| `InputShape` | A request field named by `input` cannot take a text token. |
| `TokenField` | The issuing request's answer lacks the token field or its type is not text. |
| `ExpiryField` | The expiry field is absent, has a type other than time or integer, or shares the token field's name. |
| `IssueClears` | The issuing request also clears the cookie. |
| `UnknownCode` | The code is outside the [allowed set](#errors) for overrides. |
| `Status` | The status is outside 400 through 599, or differs from 500 for `InternalError`. |
| `DuplicateStatus` | The contract overrides a code more than once. |

#### Name as address

This variant passes the request name `register` to `expose`.
The registry lists the address `/auth/register`.

```rust
let bad = transport_http::Contract::new("/api").expose(["register"]);
if let Err(error) = bad.check::<tasks::generated::App>() {
    println!("{error}");
}
```

`check` reports the unknown address.

```text
Invalid HTTP contract: [UnknownRequest("register")]
```

## `serve`

[`transport_http::serve`](../src/server.rs) starts a Tokio runtime and
blocks the calling thread. Call it outside an async runtime. Pass a
function to start the app, the contract, [deployment settings](#settings)
and a future that completes to request [shutdown](#shutdown-and-serveerror).

A *write* is a request that can change data. One writer thread runs
writes. It calls `start` once to build the app. The arguments are Unix
time in milliseconds, a seed and a function that fills a byte slice
with OS randomness. `Entropy` below abbreviates that function pointer type.
`engine::Fault` describes an app failure.

```rust
type Entropy = fn(&mut [u8]) -> Result<(), engine::EntropyUnavailable>;

pub fn serve<A: Served>(
    start: impl FnOnce(u64, u64, Entropy) -> Result<A, engine::Fault> + Send + 'static,
    contract: Contract,
    settings: Settings<A>,
    shutdown: impl std::future::Future<Output = ()>,
) -> Result<(), ServeError>
```

### Request exposure

Assign each registry address to HTTP or to one *driver*, a caller
inside the server that runs requests without HTTP. Reserve unserved
test addresses in `Settings::test_only`.

If assignment fails, `serve` returns `ServeError::Exposure` before
it checks the contract. For example, selecting `register` by name can
leave `/auth/register` unserved. Use `Contract::check` to see contract
errors independently. The exposure error lists the following
`ExposureIssue` variants.

| Variant | Cause |
| --- | --- |
| `Unserved` | No transport or test reservation. |
| `MultipleTransports` | More than one driver registration or both HTTP and a driver. |
| `TestOnlyServed` | A transport serves a reserved address. |
| `UnknownRequest` | Unknown driver or test address. |

### Settings

[`Settings<A>`](../src/lib.rs) holds deployment settings. An *origin*
here means the scheme, host and any non-default port seen by the browser.
Use the browser's exact HTTP or HTTPS spelling, with lowercase scheme
and host, no trailing slash, credentials, path or wildcard.

These fields select the listener and callers. Changing `bind` leaves
`public_origin` unchanged.

| Field | Default | Use |
| --- | --- | --- |
| `bind` | `127.0.0.1:8080` | Listen on this socket address. Port zero lets the OS choose. |
| `public_origin` | `http://localhost:8080` | Accept this `Origin`. |
| `allowed_origins` | Empty | Accept these additional origins. |
| `cross_origin_credentials` | `false` | Allow credentials for accepted origins and use `SameSite=None` when true. |
| `drivers`, `test_only` | Empty | Register drivers or reserve addresses for tests. |

A *flow* groups changes that the engine commits or rolls back together.
A *journal* records commits for recovery. A *sync* makes a batch of
commits durable. The writer syncs before waiting for work. With work
pending, it checks both batch limits between flows and syncs when it
reaches either limit.

A [request key](#request-keys) identifies repeated attempts at one
write. These limits control capacity, batching and how long the server
accepts a key. Use positive values except for `request_key_retention`,
which permits zero.

| Field | Default | Applies to |
| --- | --- | --- |
| `connection_limit` | 128 | Concurrent connection tasks, including keep-alive and response delivery. At the limit the server pauses acceptance. |
| `body_limit` | 1,048,576 | Bytes per request body. |
| `json_value_limit` | 16,384 | Root plus every nested JSON value. Field names do not count. |
| `reader_threads` | One less than `std::thread::available_parallelism()` reports. The server uses 1 if the count is 1 or unavailable. | Threads for read-only requests. |
| `queue_size` | 64 | Slots in each of the read and write queues. Maximum `tokio::sync::Semaphore::MAX_PERMITS`. |
| `commit_batch_writes` | 64 | Unsynced commits. |
| `commit_batch_age` | 10 ms | Time since the writer first saw an unsynced commit in the batch. The writer checks between flows. |
| `request_key_retention` | 24 h | Age from key issue time, in whole milliseconds. |

The server enforces a separate deadline for each phase below. Use
nonzero `Duration` values. At startup, `serve` checks that adding each
timeout to the current Tokio instant succeeds. It also requires
`duration.as_millis() < u128::from(u64::MAX - 2)` to stay below Tokio's maximum
timer tick. Tokio reserves the two highest values for timer state.

| Field | Default | Deadline |
| --- | --- | --- |
| `header_timeout` | 5 s | Read headers, including the wait between requests. |
| `body_timeout` | 10 s | Read the whole body. |
| `queue_timeout` | 30 s | Wait until a worker [claims the request](how-it-works.md#can-a-timeout-stop-a-registration), including the wait for app access. |
| `response_timeout` | 30 s | Write to the socket from the first write through flush. |
| `driver_shutdown_timeout` | 10 s | Join all drivers against one shared deadline. |

Neither `queue_timeout` nor `response_timeout` limits a running flow.
At claim time, the worker skips a request if the HTTP handler has
closed the reply channel or the queue deadline has passed. A client
that disconnects cannot tell whether the worker has claimed the write.
See [lost answers](how-it-works.md#what-if-the-caller-misses-the-answer).

Terminate TLS at a reverse proxy. Keep the proxy's upstream idle timeout
below `header_timeout`. Account for idle upstream connections in
`connection_limit`. Set a proxy response deadline that allows for app
work. Close the upstream connection if the downstream client stalls.

#### Callbacks

`clock` returns Unix milliseconds as a `u64`. It defaults to the system
clock. The server keeps app time monotonic by taking the maximum of
the new sample and the previous value. At startup and when starting a
flow, it also uses the app's committed time as a lower bound.

`seed` returns `Result<u64, std::io::Error>` and defaults to OS randomness.
The writer takes a seed at startup, for each write and for each
[`after` run](how-it-works.md#which-changes-can-a-reader-see), a separate
flow that a composition schedules after a commit.

`on_listening` defaults to doing nothing. It receives the bound socket
address and a [writer handle](#writerhandle) before the accept loop.
Return promptly. The writer drains pending `after` runs and syncs before
marking the app ready. Check `/health/ready` from another thread before
submitting work.

### `WriterHandle`

Clone the handle from `on_listening` for in-process work such as
seeding or taking a snapshot. Both methods block. The writer syncs
prior commits before calling `work` with the app, time in Unix
milliseconds and seed.

```rust
pub fn run<R: Send + 'static>(
    &self,
    work: impl FnOnce(&mut A, u64, u64) -> R + Send + 'static,
) -> Result<R, RunError>

pub fn run_shared<R: Send + 'static>(
    &self,
    work: impl FnOnce(&A, u64, u64) -> R + Send + 'static,
) -> Result<R, RunError>
```

Both methods use the write queue. `run` takes exclusive access and
waits for pending `after` runs and durability before returning.
`run_shared` takes shared access on the writer thread. Readers can
run concurrently.

Never wait for another writer job inside a callback, including through
HTTP or another thread. These [`RunError`](../src/writer.rs) variants
also cover driver calls.

| Variant | Cause |
| --- | --- |
| `Unavailable` | Startup or shutdown prevents admission. |
| `Full` | No write queue slot for a handle call. |
| `Reentrant` | An app worker tries to wait on the writer. |
| `Unregistered` | A driver calls an address outside its registration. |
| `Stopped` | A worker or queue stops before the operation completes. |

### `Driver` and `DriverContext`

A *concept instance* is a named use of a concept in the
[app file](../../../example-apps/tasks/app/Tasks.app).
Pass `Driver::new` the driver's request addresses, the instance names
to watch for changes and the function to run. For example, the
[Tasks mail driver](../../../example-apps/tasks/src/drivers/mail.rs)
watches `Mailing`.

Once the app is ready, the server calls `run` on a driver thread and
passes a [`DriverContext<A>`](../src/drivers.rs) to it.

```rust
pub fn new(
    addresses: impl IntoIterator<Item = &'static str>,
    watches: &'static [&'static str],
    run: impl FnOnce(DriverContext<A>) + Send + 'static,
) -> Self
```

#### Waiting for work

On `DriverContext`, `store_id` returns the journal's 16-byte identity
or a random identity for an in-memory run. `now` reads the app clock
in Unix milliseconds. `durable_sequence` returns the latest durable
commit number.

```rust
pub fn store_id(&self) -> [u8; 16]
pub fn now(&self) -> Result<u64, RunError>
pub fn durable_sequence(&self) -> u64
pub fn wait_past(&self, sequence: u64, deadline: Option<u64>) -> Wake
pub fn wait_past_or(
    &self,
    sequence: u64,
    deadline: Option<u64>,
    ready: impl FnMut() -> bool,
) -> Wake
pub fn notify(&self)
```

Read `durable_sequence()` before querying for work so a change during
the query can wake the driver. Pass that sequence to `wait_past`.
Use an absolute deadline in Unix milliseconds or `None` for no deadline.

`wait_past_or` also checks for local work. Publish the work before
calling `notify()` to wake the driver. The server calls `ready` under
a lock. Do not call into the writer from `ready`.

The wait methods return the first applicable `Wake` variant in this order.

| Variant | Condition |
| --- | --- |
| `Stopping` | Shutdown or failure. Stop claiming work. |
| `Advanced(sequence)` | A watched instance has a later durable change. |
| `Notified` | The local readiness check returns true. |
| `Deadline` | The app clock reaches the deadline. |

#### Calling the app

Use `request` to start work. Use `report` for the outcome of work
already underway. For example, the mail driver calls `request` at `mail claim`
before sending a message. It calls `report` at `mail sent` or `mail failed`
once the provider returns.

When `is_stopping()` returns true, stop claiming work. During graceful
shutdown, workers skip unclaimed `request` calls. The server still
accepts `report` calls until the drivers join or reach the
[shutdown deadline](#shutdown-and-serveerror).

Both calls take an `engine::wire::Value`, the Rust representation of
the input. They wait for queue space and durability without using a
request key. A [`RunError`](#writerhandle) means delivery failed.
Otherwise `engine::Reply<Value, Code>` carries the app outcome.
`Answered` holds the answer, `Failed` and `CommittedError` hold an
error code, and `Faulted` holds a trace ID. `CommittedError` means the
app kept its changes.

```rust
pub fn is_stopping(&self) -> bool
pub fn request(&self, address: &str, input: Value) -> Result<Reply<Value, Code>, RunError>
pub fn report(&self, address: &str, input: Value) -> Result<Reply<Value, Code>, RunError>
```

#### Driver workers

Use `with_workers` to create a thread scope and `spawn_worker` to
start a worker in it. The scope waits for its workers to finish.
A panic in either callback or a failure to spawn a worker signals the
server to stop. `log_error` sends a message to the server log.
The signatures use `std::thread` and `std::io`.

```rust
pub fn with_workers<'env>(
    &'env self,
    work: impl for<'scope> FnOnce(&'scope thread::Scope<'scope, 'env>),
)
pub fn spawn_worker<'scope>(
    &'scope self,
    scope: &'scope thread::Scope<'scope, '_>,
    work: impl FnOnce() + Send + 'scope,
) -> io::Result<()>
pub fn log_error(&self, error: impl std::fmt::Display)
```

#### In-memory Tasks server

This variant of the [Tasks server](../../../example-apps/tasks/src/bin/serve.rs)
registers two [Tasks drivers](../../../example-apps/tasks/src/drivers/).
`timing()` handles due jobs. `mail(...)` writes messages to files.
`FileProvider::temporary(None)` creates a private directory for them
in the system temporary directory. `tasks::start` keeps app
data in memory. The pending future leaves shutdown to process signals.

```rust
use tasks::drivers::{FileProvider, mail, timing};
use transport_http::{Settings, serve};

fn serve_tasks() -> Result<(), Box<dyn std::error::Error>> {
    let settings = Settings {
        drivers: vec![timing(), mail(FileProvider::temporary(None)?)],
        ..Settings::default()
    };
    serve(tasks::start, tasks::http(), settings, std::future::pending())?;
    Ok(())
}
```

### Shutdown and `ServeError`

Finish the shutdown future with `()`, send SIGINT or SIGTERM on Unix,
or use Ctrl-C on other platforms. The server stops accepting connections,
signals drivers to stop and accepts their reports until they join or
reach the shutdown deadline. If a driver misses the deadline, the
server logs `driver shutdown deadline elapsed` and stops waiting for
it. The driver thread can still be running when `serve` returns.

Workers drain admitted work. The writer finishes `after` runs, syncs
and finishes the journal. Connections have one second after the writer
stops to finish HTTP responses.

`serve` returns `Ok(())` on clean shutdown. A driver timeout alone
does not change that result. Use the [`ServeError`](../src/lib.rs)
variant to locate failures.

| Variant | Cause |
| --- | --- |
| `Exposure` | Request assignment failed. |
| `Contract` | Contract check failed. |
| `Settings` | Invalid settings, including malformed origins. |
| `Origin { canonical }` | Use the supplied canonical spelling of the origin. |
| `Io` | Runtime, socket, signal, thread or randomness failure. |
| `Startup` | App startup returned a fault. |
| `Driver` | Driver thread failure or panic. |
| `AfterBlocked { reaction, run, fault }` | An `after` run can neither finish nor record its failure. |
| `WriterStopped` | App worker failure, including a failed journal sync. |

A connection task panic closes that connection. Other connections keep
running. For worker failure with an outstanding write, see
[commit outcomes](#commit-outcomes).

### Logging

The [logger](../src/log.rs) writes to standard error. The HTTP handler
logs the method, path (up to 256 bytes, without query), status, code,
elapsed milliseconds and a trace ID for faults.

In this run the app cannot get random bytes for registration. The
writer logs the request name, app time in Unix milliseconds and seed.
Use `trace=0` to match the app fault to the HTTP request and the
[500 response](#commit-outcomes).

```text
application fault trace=0 request="register" now=1797058353330 seed=14893649847100595909
method=POST path="/api/auth/register" status=500 code="InternalError" duration_ms=1270 trace=0
```

A handler that exits before producing a response logs 499
`ClientClosed`. The server sends no such HTTP status.

When the 256-line queue fills, the server drops log lines. The logging
thread reports the count when output resumes. Shutdown allows 100 ms
for a final flush.

`install_panic_hook()` replaces the process-wide panic hook. Install it
once at process startup to log panic locations and messages.
`report_fatal(format_args!(...))` writes an exit diagnostic with a
100 ms flush limit. The caller chooses the exit code.

## HTTP routes

Match the path exactly. The server ignores the query string. For
HTTP/1.1 send one nonempty `Host` without a comma. If using
`Transfer-Encoding`, send only `chunked`.

A single `Origin` is optional. If present, it must match an accepted
origin. The server echoes that origin in `Access-Control-Allow-Origin`,
exposes the [replay header](#request-keys) to browser scripts and sets
`Access-Control-Allow-Credentials: true`
when `cross_origin_credentials` is true. Service responses carry
`Cache-Control: private, no-store` and `Vary: Origin`. Hyper can reject
malformed framing before the handler adds headers or logs the request.

Use POST even for read-only requests. These methods cover app calls,
browser preflight and health checks.

| Method and path | Request | Response |
| --- | --- | --- |
| `POST /api/auth/register` or another exposed path | One `Content-Type: application/json` header and a JSON body. The server ignores media type parameters. | 200 with the answer as JSON, or an [error](#errors). |
| `OPTIONS` on an exposed path | Allowed `Origin` and one `Access-Control-Request-Method: POST`. | 204. Allows `POST` and headers `Content-Type, Idempotency-Key`. |
| `GET /health/live` | No app inputs. | 200 `{}` even during startup. |
| `GET /health/ready` | No app inputs. | 200 `{}` when workers accept requests, otherwise 503 `Unavailable`. A full queue alone does not change readiness. |
| `HEAD` on either health path | Same as GET. | Same status without a body. |

### JSON and TypeScript types

The [JSON decoder](../../engine/src/wire/json.rs) requires UTF-8,
unique object keys and at most 64 nested containers. Use plain integer
notation from −9,007,199,254,740,991 through 9,007,199,254,740,991.
Fractions and exponents in JSON numbers give `BadInput`. A generated
write faults before commit if its answer contains an out-of-range integer.

A *brand* distinguishes values of the same primitive type at compile
time. For example, TypeScript rejects an identity from `Tasking.Tasks`
where an identity from `Authenticating.Users` belongs. The
[generator](../src/client.rs) maps each registry type to JSON and
TypeScript as follows.

| Registry type | JSON | TypeScript |
| --- | --- | --- |
| Text, boolean, integer, null | Corresponding primitive | `string`, `boolean`, `number`, `null` |
| Time | Nonnegative integer milliseconds | `Millis` (branded number) |
| Decimal | Plain decimal string such as `"12.5"`. Inputs also accept integers. | `Decimal` (branded string), `Decimal \| number` for input |
| Identity | Origin (such as the set name `Authenticating.Users`), `~` and a positive `u64` without leading zeros, as in `"Authenticating.Users~1"` | Branded string such as `AuthenticatingUsersId`, a union of allowed brands or `Identity` for an unspecified origin |
| Classification | One of the declared strings | Union of string literals |
| Row | Object with named fields | Object type, or `Record<string, never>` for no visible fields |
| Optional field | May be absent | Property with `?` |
| Nullable value | Value or `null` | Union with `null` |
| List, set | Array. Set members must be distinct. | `Array<T>` |
| Tuple, alternatives | Fixed-length array, or a value matching an alternative | Tuple, or union |
| Credential | Underlying value unless moved to a cookie | Underlying type |
| Any | Any wire value | `unknown` |

### `SessionCookie`

A cookie binding moves a session token between the browser and the app.
The [Tasks contract](../../../example-apps/tasks/src/lib.rs) uses these
fields. Use request names for `issue` and `clear`.

```rust
transport_http::SessionCookie {
    name: "__Host-tasks",
    input: "session",
    issue: "login",
    token: "session",
    expiry: "expiresAt",
    clear: &["logout"],
}
```

Start `name` with `__Host-` followed by a valid HTTP header name.
At least one exposed request must have the named input. Each occurrence
must accept text. The server rejects that field in the body on bound
routes. It ignores malformed cookie pairs and rejects multiple valid
values for the bound cookie.

Without the cookie, the server omits an optional input, supplies `null`
for a nullable input and returns `Unauthorized` for a required input
unless a [replay](#request-keys) supplies the outcome.

On a successful `issue` request, the server removes the text token and
expiry from the answer. Use distinct answer fields. The expiry must be
a time or integer in nonnegative Unix milliseconds. The client types
omit both fields and the bound input. The token must be nonempty
and use [cookie characters](../src/session.rs). The complete `Set-Cookie`
value must fit in 4,096 bytes.

The server sets `Max-Age` to the remaining lifetime in seconds, rounded
up from the request time with a minimum of zero. It sets `Path=/`,
`Secure`, `HttpOnly` and `SameSite=Strict` (`None` with cross-origin
credentials). A fresh `clear` request clears the cookie on success,
a committed error or `Unauthorized`. Other routes leave it alone on
`Unauthorized`. Replays never issue or clear cookies.

## Errors

The `error` field holds an error code. When the app refuses a request,
the code names the reason. The default status for an app error is 400
for `BadInput`, 401 for `Unauthorized`, 403 for `Forbidden`, 404 for
codes ending in `NotFound` and 409 for other codes. `InternalError`
always uses 500.

Use [`Contract::status(code, status)`](#contract-and-client_ts) at most
once per code. Use a status from 400 through 599. The contract accepts
codes declared by an exposed request, plus `BadInput`, `Unauthorized`,
`Forbidden` and `NotFound`.

[Tasks](../../../example-apps/tasks/src/lib.rs) overrides the default
409 with `.status("UsernameInvalidLength", 400)` for a
[short username](../README.md#short-username). It keeps the default
409 for `UsernameTaken`. Registering `ada` again with a new key gives
this body.

```json
{"error":"UsernameTaken"}
```

The server uses these statuses for transport errors even when the
contract overrides the same code for app errors. Each 503 carries
`Retry-After: 1`. See also [request key errors](#request-keys).

| Status and code | Cause |
| --- | --- |
| 400 `BadInput` | Invalid host, transfer coding, body, JSON or session input, including excess JSON values. |
| 401 `Unauthorized` | Missing required session. |
| 403 `Forbidden` | Disallowed or repeated origin. |
| 404 `NotFound` | No matching route. |
| 405 `MethodNotAllowed` | Unsupported method on an exposed path. Includes `Allow: POST`. |
| 408 `RequestTimeout` | Body read deadline. |
| 413 `PayloadTooLarge` | Body exceeds the byte limit. |
| 415 `UnsupportedMediaType` | Missing, repeated or unsupported content type. |
| 500 `InternalError` | Fault. See [commit outcomes](#commit-outcomes). |
| 503 `Unavailable` | App unavailable, queue full or deadline reached before claim. |

This server omits `at` from error bodies. The TypeScript client accepts
an extra string field named `at` only on an uncommitted 400 `BadInput`
and drops it from the result. The [client test](../tests/fixtures/blog/live.ts)
uses `"at":"/post"` to indicate the input field.

### Commit outcomes

An ordinary refusal rolls back the flow. A write that ends with
[`commit error`](how-it-works.md#can-the-server-replay-an-error)
keeps its changes. The server includes `"committed":true` with the
error code. A failure to encode the response or issue a cookie after
a successful write also carries this marker.

A fault gives 500 `InternalError` with a `trace` string. This body
matches the [registration log entries](#logging).

```json
{"error":"InternalError","trace":"0"}
```

Numeric IDs refer to app faults. The app keeps the latest 256 faults
with time and seed (zero seed for reads) and up to 256 failed `after`
runs. Transport trace IDs start with `http-`.

If a worker stops before the handler receives the outcome, the handler
checks the request's recorded commit sequence. With no sequence, it
returns a 500 fault. With a durable sequence, it adds `"committed":true`.
With a sequence of unknown durability, it closes the connection without
a response. Check the outcome before repeating an unkeyed write.

## Request keys

A *request key* identifies one write across attempts. Keep the key
secret. A matching retry can retrieve the outcome without the
original session.

Send one `Idempotency-Key` header per keyed write. Use unsigned Unix
milliseconds without leading zeros, a dot and 16 to 64 random bytes
in hexadecimal (two digits per byte). The writer checks the issue time
against the app clock. Generate a fresh key for each new write.
The TypeScript client's `createRequestKey()` produces keys in this format.

```http
Idempotency-Key: 1797053348395.8524aca030bb313843679e4166c1385f
```

Read-only requests ignore the header. For a write to accept a key,
the registry must include a request function that takes keys.
The server rejects keys on writes that issue cookies or contain
a credential (`Shape::Credential`) anywhere in the answer type.

The engine compares the address and decoded, re-encoded input, excluding
the cookie-bound field. It sorts object fields and set members and
preserves list order. On a match the server *replays* the recorded answer
or committed error with `Idempotent-Replayed: true`.

A refusal or flow fault leaves a fresh key available. For a keyed
write, a JSON answer or error code over 64 KiB faults the flow and
rolls back the write.

The *cutoff* is the latest issue time among records the engine has
removed. Each new keyed commit can remove up to two expired records
and advance the cutoff.

Use these codes to identify why the server rejected a key.

| Status and code | Cause |
| --- | --- |
| 400 `RequestKeyInvalid` | Malformed key, repeated header, issue time over five minutes ahead, or ineligible write. |
| 409 `RequestKeyReused` | Existing record for a different address or input. |
| 409 `RequestKeyExpired` | Key older than retention, or absent record with issue time at or before the cutoff. |

After `RequestKeyExpired`, check the outcome before using a new key.
Restoring an older backup can lose later records. A still-valid retry
can then run again. See [request key storage](../../../notes/engine/11-request-keys.md).

## TypeScript client

`createClient(options?)` uses `baseUrl: ""` and
`credentials: "same-origin"` by default. The client removes trailing
slashes from `baseUrl` and appends the full contract path. Outside the
browser, set `baseUrl` to the server origin. Include any proxy prefix.
For cross-origin cookies use `credentials: "include"` and configure both
the origin and credentials on the server.

Call `client.call(address, input, signal?, requestKey?)` or
`client.requests[address](input, signal?, requestKey?)`. The optional
signal is an `AbortSignal`. Each call returns a promise. For a registration
call, these exported types describe the result.

```ts
import type { Requests, Result } from "./client"

type Registration = Requests["/auth/register"]
type RegistrationResult = Result<Registration["answer"], Registration["error"]>
```

The client sends a key automatically on eligible writes.
`createRequestKey()` uses `Date.now()` and 16 random bytes. To retain
a key across reloads, save it with the input before the first send.
Use a server that supports keys on every attempt, including during
rollbacks. A server that ignores keys can run a write twice.

For a keyed write such as Tasks registration, the client makes up to
three attempts with the same key if fetching or reading the body fails.
An abort stops retries. The client stops retrying once it reads the
body, even for HTTP errors or invalid responses.

Calls without a key make one attempt. For example, Tasks `login` issues
a session cookie, so it cannot take a request key.

### `Result` and `ClientError`

Check `ok` first. Success has `ok: true` and `value`. Failure has
`ok: false` and `error`, a string from the request's `error` type or
from `ClientError`. `ClientError` is a union of string codes for
HTTP rejections and client failures. Extra fields such as `status`,
`requestKey` and `trace` belong to the result object.

For example, a simulated 200 response to registration contains
`{"user":"Tasking.Tasks~1"}`. The client expects a user identity,
so the result includes the status and the key for a retry.

```json
{"ok":false,"error":"InvalidResponse","status":200,"requestKey":"1797053348395.8524aca030bb313843679e4166c1385f"}
```

Use these conditions to interpret the result fields.

| Result | Condition and fields |
| --- | --- |
| Success | HTTP 200 and a valid answer. `value` retains extra answer fields. |
| App or transport error | Recognized code and matching status. `committed: true` for a committed error. Faults include `trace`. |
| Replay | Adds `replayed: true` to a success or committed app error. |
| `InvalidInput` | Unknown address or input cannot serialize, including unsafe or fractional numbers. No send. |
| `RequestKeyInvalid` | Client rejects an explicit key on an ineligible write before sending. The server can also return this code. |
| `NetworkError` | Fetch or body read failed, including an abort. Includes `requestKey` for a keyed call. |
| `InvalidResponse` | HTTP response failed validation. Includes HTTP `status` and, for a keyed call, `requestKey`. |

The [runtime](../src/client/runtime.ts.in) requires `application/json`,
valid UTF-8, unique JSON keys and safe integer spelling. It checks
declared answer fields and set uniqueness. An older client accepts a
new answer field. It returns `InvalidResponse` for an unknown error
code, an unexpected error field or a mismatched status.

The client accepts `committed: true` only for a write with a declared
committed error code or a transport fault with an `http-` trace.

`NetworkError` and `InvalidResponse` can leave a write's outcome unknown.

- For a keyed write, retry with the returned `requestKey` and the original
  input. The client may already have tried registration three times.
  If the server returns [`RequestKeyExpired`](#request-keys), check the
  outcome before using a new key.
- For an unkeyed write, check the outcome before repeating the call.
  Tasks `login` makes one attempt and returns no `requestKey`. Even if
  the browser never receives the cookie, the app may have started a
  session. Repeating `login` can start another one.
