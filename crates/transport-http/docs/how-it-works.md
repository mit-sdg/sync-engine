# How the server handles a request

Follow a [Tasks registration](../README.md#registering-a-user) from
the generated client to the server and back. If the connection closes
before the HTTP response arrives, the account may already exist.

## How does the client find the right request?

The app declares each request in a *composition*, a file that combines
operations into requests and rules. This request calls one operation,
the action `Authenticating.register`.

```text
request register(username, password) at "/auth/register"
  user = Authenticating.register(username, password)
  answer (user)
```

The generated Rust app lists each request in its *request registry*.
Each entry holds the input and answer types and the request function
the server calls. The HTTP contract selects requests by address
with `Contract::expose` and adds a base path.

The TypeScript generator checks the contract against the registry.
For each exposed request it generates input and answer types and
code to check the answer at runtime. Select a method with
`client.requests[address]` or call `client.call(address, input)`.

The server logs the request name when the app reports a fault. Use
these identifiers to match a log entry to a client call or an HTTP path.

| Where | Identifier for registration |
| --- | --- |
| Request name in the composition and fault log | `register` |
| Address in the registry, `Contract::expose` and the client | `/auth/register` |
| HTTP path with the Tasks base path `/api` | `/api/auth/register` |

### Who calls requests outside HTTP?

A *driver* runs inside the server and calls the app without HTTP.
Its addresses need not be paths. For example, the
[Tasks mail driver](../../../example-apps/tasks/src/drivers/mail.rs)
claims a message for delivery at the address `mail claim`.

At startup the server checks that HTTP or one driver handles each
request. It rejects missing or duplicate assignments. A test can
[reserve an address](reference.md#request-exposure) without serving it.

## Why can two mistakes give the same HTTP status?

A missing password and a short username both give 400. The error
code tells you which check failed. A valid `POST /api/auth/register`
uses `Content-Type: application/json` and this body.

```json
{"username":"ada","password":"example-only"}
```

The server decodes the JSON. The request function converts the fields
to Rust values before the action checks the username. Tasks
[overrides the status](reference.md#errors) for `UsernameInvalidLength`
to match the default for `BadInput`.

Each variant changes one field to show where the request stops.

| Variant | Body | Check | HTTP response |
| --- | --- | --- | --- |
| Missing password | `{"username":"ada"}` | The request function requires `password`. | 400 `{"error":"BadInput"}` |
| Short username | `{"username":"ad","password":"example-only"}` | The action refuses a two-letter username. | 400 `{"error":"UsernameInvalidLength"}` |

The server can also return 400 `BadInput` before calling the request
function. It rejects duplicate field names and limits the
[number of JSON values](reference.md#settings). The valid body counts
as three values, the object and its two strings.

## Why does the client leave out the session token?

Tasks uses a cookie to carry the session token. The
[README example](../README.md#run-the-server-and-client) registers an
account over plain HTTP. The browser example uses HTTPS because the
cookie has the `Secure` attribute. A reverse proxy handles HTTPS and
forwards requests to Tasks over HTTP. Set `TASKS_PUBLIC_ORIGIN` to
the HTTPS origin the browser uses.

After registration, the user signs in with a separate `login` request
and reads the account with `me`. A *session* links a token to the
signed-in user. The [accounts composition](../../../example-apps/tasks/app/compositions/accounts.composition)
defines `activeUser`, a *view* that looks up the user for a valid session.

```text
view activeUser(session) : optional (user)
  user = Sessioning.getUser(session)

request login(username, password) at "/auth/login"
  user = Authenticating.authenticate(username, password)
  started = Sessioning.start(user)
  answer (session: started.token, started.expiresAt, user)

request me(session) at "/auth/me"
  user = activeUser(session) otherwise Unauthorized
  username = Authenticating.getUsername(user)
  email = Profiling.getEmail(user) otherwise none
  answer (user, username, email)
```

`otherwise` specifies what to do when a lookup finds no row.
If `activeUser` finds no user, `me` fails with `Unauthorized`.
If `getEmail` finds no address, `otherwise none` lets `me` continue
with `email` set to `null`.

When `ada` signs in with the same password, the app answer includes
`session`, `expiresAt` and `user`. The [cookie binding](reference.md#sessioncookie)
tells the server to put the token in an HTTP-only cookie and calculate
its lifetime from `expiresAt`. Only `user` remains in the JSON body.

```json
{"user":"Authenticating.Users~1"}
```

On a same-origin call to `me`, the browser sends the cookie and the
client sends `{}` as the body. The server supplies `session` in the app
input. The generator omits the two cookie fields from the TypeScript
answer type for `login` and `session` from the input type for `me`.

The picture traces the token from the app answer to the app input.
It shows which values travel in HTTP headers and which stay in JSON.

![The login answer fields session and expiresAt become the __Host-tasks cookie and its Max-Age, and only user stays in the JSON body. For me, the cookie and the empty body become the app input session.](images/session-cookie.svg)

The new account has no email address, so `me` returns this answer.

```json
{"user":"Authenticating.Users~1","username":"ada","email":null}
```

Without the cookie, `me` gets 401 `Unauthorized`. The server always
rejects a cookie-bound field such as `session` in the body.

## Can a timeout stop a registration?

After decoding the JSON and handling any cookie, the server puts the
request in one of two queues. A *write* can change app data.
One writer thread takes writes such as registration from the write
queue. A pool of reader threads takes read-only requests such as
`me` from the read queue. A full queue gives 503 `Unavailable`.

A worker (a reader or the writer) *claims* a request when it takes
responsibility for running it. First it must get access to the app.
Readers can share access. The writer needs exclusive access. The
queue timeout includes the wait for access, even after the worker
takes the request out of the queue.

The worker and the queue timer share a flag called `claimed`. Only
one can set it first.

- If the timer sets it first or the worker finds the deadline has
  passed, the server returns 503 `Unavailable` and skips the request.
- If the writer claims registration first, the server waits for the
  outcome even past the deadline. A disconnect no longer cancels the write.

The engine groups the changes in a *flow* and commits or rolls back
all of them together.

The server also limits the time it spends reading headers, reading
the body and writing the HTTP response. A connection occupies a slot
throughout the exchange, including the wait for the app. See
[server settings](reference.md#settings) for the deadlines.

## Why can a refusal wait for a commit?

A *commit* makes a flow's changes visible to other requests. When
the app uses a [journal](../../persistence/README.md), it records
commits for recovery after a restart. A *sync* makes those commits
durable. The writer can group several commits in one sync. Readers
can run during the sync.

### Two registrations

Two callers try to register `ada`. The first registration commits.
The second sees the account and the action refuses with
`UsernameTaken`. If the server sent the refusal before the first
commit became durable, a crash could erase the account the second
caller just learned about.

The journal numbers commits in order. The latest commit number is
the *committed sequence*. A worker uses that sequence as a
*watermark*, the commit number that must be durable before the server
can send the HTTP response.

In the picture the first registration advances the committed sequence
from N−1 to N. The refusal adds no commit, so both responses have
watermark N. One sync through N releases both.

![The first registration commits N while the second waits in the queue. The second refuses with UsernameTaken. Both responses have watermark N, and one sync through N releases the 200 and the 409 together.](images/one-sync.svg)

### Which changes can a reader see?

A reader takes the latest committed sequence as its watermark while
it holds shared access, just before it reads. A write can span
several commits before the writer takes its watermark.

A *reaction* is a rule in a composition that runs in response to an
event such as a successful action. For an
[`after` reaction](../../../notes/compositions/02-language.md#after-commit),
the triggering flow queues work for a separate flow, an `after` run.
The writer processes these runs after the triggering flow commits
and before taking the write's watermark.

The writer releases exclusive access between flows. Suppose the
request commits at N and an `after` run commits at N+1. A read
between the two sees the original change alone, even if its response
arrives after N+1. To read after the writer finishes the queued runs,
wait for the write's success response before starting the read.

### When does the writer sync?

The writer syncs outstanding commits before waiting for work.
With writes or `after` runs pending, it checks the
[batch size and age](reference.md#settings) between flows and syncs
when it reaches either limit. A long flow can delay the next check
and hold a response past the age limit.

## What if the caller misses the answer?

Suppose you send a request to register `ada` and lose the connection.
If a new registration gets `UsernameTaken`, you still cannot tell
whether your first attempt created the account.

A *request key* identifies one write across attempts. The client sends
it in the `Idempotency-Key` header. The writer handles attempts in order
and looks up the key before running the flow. For a new key the engine
records the answer in the same commit as the account.

With the same key and matching input, the next attempt gets a *replay*.
The writer skips the action and its reactions and waits for the current
committed sequence to become durable. Changing the username under a
recorded key gives `RequestKeyReused`.

### Can the server replay an error?

A refusal such as `UsernameInvalidLength` leaves no record. A
composition can use `commit error` to keep changes and return an error
code. In the [expired session example](../../../fixtures/compositions/commons/R12.composition)
from the Commons test files, the app ends the session before denying
access.

```text
if Sessioning.isExpired(session, at: now)
  Sessioning.end(session)
  commit error Unauthorized
```

For a keyed write, the engine records this outcome for replay.
The server includes `"committed":true` in the error body.

### What if the client rejects the response?

The client checks the HTTP status, JSON and answer type. For registration,
the `user` field must contain a user identity such as
`Authenticating.Users~1`. If a 200 response contains `Tasking.Tasks~1`,
an identity from the task board's set of tasks, the client returns
[`InvalidResponse`](reference.md#result-and-clienterror). If the
response is missing or invalid, retry the request with the
[original key](reference.md#request-keys) and input.

## Changing the transport

Use this map to find the code and tests for each decision.

| To change | Start here |
| --- | --- |
| Paths, exposure and cookies | [Contract](../src/contract.rs), [drivers](../src/drivers.rs), [sessions](../src/session.rs) and [policy tests](../tests/http/policy.rs) |
| Connection limits, deadlines or shutdown | [Server](../src/server.rs), [socket writes](../src/write_deadline.rs) and [lifecycle tests](../tests/http/lifecycle.rs) |
| HTTP validation, responses and logs | [Handler](../src/http.rs), [response](../src/response.rs) and [logger](../src/log.rs) |
| Queue admission and app access | [Writer](../src/writer.rs) and [readers](../src/writer/readers.rs) |
| Journal sync and response release | [Batch](../src/writer/batch.rs), [release](../src/writer/release.rs) and [group commit tests](../src/writer/group_tests.rs) |
| Replays | [Key tests](../tests/http/request_keys.rs) and the [engine's records](../../engine/src/application/request_key.rs) |
| TypeScript types and response checks | [Generator](../src/client.rs), [runtime](../src/client/runtime.ts.in) and [live client tests](../tests/fixtures/blog/live.ts) |

### Threads and locks

Hyper runs connection tasks on a single-threaded Tokio runtime.
The app runs synchronously on worker threads. The writer holds a mutex
while it waits for the app's write lock. Readers pass through that mutex
before taking the read lock, so new readers have to wait behind the writer.

### Releasing responses

A worker registers a callback under the mutex that protects the
durable sequence (the latest durable commit number). If the sequence
has reached the watermark, the callback runs immediately. Otherwise,
`Release::advance` runs it when the sequence catches up. The callback
passes the outcome to the HTTP handler without waiting for the socket.

The [group commit notes](../../../notes/engine/09-group-commit-and-parallel-reads.md)
describe the recovery guarantees behind the release rule.
