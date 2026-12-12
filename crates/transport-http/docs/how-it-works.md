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

If the app reports a fault during registration, the server's writer
thread logs the request name. The HTTP handler logs the path. A trace
ID links the [two log entries](reference.md#logging) to the error
response. Use these identifiers to match the client call to the logs.

| Where | Identifier for registration |
| --- | --- |
| Request name in the composition and app fault log | `register` |
| Address in the registry, `Contract::expose` and the client | `/auth/register` |
| Path in the HTTP request log, including the Tasks base path `/api` | `/api/auth/register` |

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
If `getEmail` finds no address, `otherwise none` lets `me` continue
with `email` set to `null`.

When `ada` signs in with the same password, the app answer includes
`session`, `expiresAt` and `user`. The [cookie binding](reference.md#sessioncookie)
tells the server to put the token in the HTTP-only cookie `__Host-tasks`.
The server uses `expiresAt` (Unix milliseconds) to calculate `Max-Age`
(remaining seconds). Only `user` remains in the JSON body.

```json
{"user":"Authenticating.Users~1"}
```

On a same-origin call to `me`, the browser sends the cookie and the
client sends `{}` as the body. The server takes the `session` input
from the cookie alone. The generator omits the two cookie fields from
the TypeScript answer type for `login` and `session` from the input
type for `me`.

The picture starts at the `login` app answer in the top left and
follows the token through the cookie, which the browser sends back
with `me`. It shows which values travel in HTTP headers and which stay
in JSON.

![The login app answer has session, expiresAt in Unix milliseconds, and user. The server puts session in the __Host-tasks cookie, turns expiresAt into Max-Age in remaining seconds, and keeps only user in the JSON body. The browser sends the cookie back with me, alongside the JSON body {}. The server takes the app input session from the cookie alone.](images/session-cookie.svg)

The new account has no email address, so `me` returns this answer.

```json
{"user":"Authenticating.Users~1","username":"ada","email":null}
```

Two checks can give 401 `Unauthorized`. Without the required cookie,
the server rejects the request before calling `me`. If the token passes
the cookie checks, `me` can still fail at `activeUser`. For example,
an expired session yields no user, so `otherwise Unauthorized` applies.
The server rejects `session` in the JSON body with 400 `BadInput`.

## Can a timeout stop a registration?

After decoding the JSON and handling any cookie, the server puts the
request in one of two queues. A *write* can change app data.
One writer thread takes writes such as registration from the write
queue. A pool of reader threads takes read-only requests such as
`me` from the read queue. A full queue gives 503 `Unavailable`.

A worker (a reader or the writer) *claims* a request when it takes
responsibility for running it. First it must get access to the app.
Readers can share access. The writer needs exclusive access. The queue
timeout includes the wait for access, even after the worker takes the
request out of the queue.

Before waiting for access and again at claim time, the worker checks
the queue deadline and the channel it uses to send the outcome to the
HTTP handler. If it finds the channel closed, it skips the request.

The worker and the queue timer share a flag called `claimed`. Only
one can set it first.

- If the timer sets it first or the worker finds the deadline has
  passed, the server returns 503 `Unavailable` and skips the request.
- If the writer claims registration first, the handler waits for the
  outcome even past the deadline. The engine groups the changes in a
  *flow* and commits or rolls back all of them together.

The response timeout runs from the first socket write through the
flush. Neither timeout limits the running flow.

The picture puts two registrations on one time scale with the same
queue deadline. In the first, the timer wins while the writer waits
for access. In the second, the writer claims just before the deadline.

![Two registrations are queued, taken out of the queue, and wait for exclusive access, with one queue deadline across both. When the timer wins, the handler writes 503 Unavailable at the deadline and the writer later skips the request. When the writer claims just before the deadline, the flow runs past it and the handler then writes 200. Each response timeout starts at the first socket write.](images/queue-deadline.svg)

If you disconnect, you cannot tell whether the writer found the
channel closed or claimed the request. A claimed write continues
even after a disconnect. See [lost answers](#what-if-the-caller-misses-the-answer).

A connection occupies a slot throughout the exchange, including the
wait for the app. The server also sets [deadlines](reference.md#settings)
for reading headers and the body.

## Why can a refusal wait for a commit?

A *commit* makes a flow's changes visible to other requests. When
the app uses a [journal](../../persistence/README.md), it records
commits for recovery after a restart. A *sync* makes those commits
durable. The writer can group several commits in one sync. Readers
can run during the sync.

### Two registrations

The journal numbers commits in order. The *committed sequence* is the
latest commit number. The *durable sequence* is the latest commit
number the journal has made durable. In the
[README example](../README.md#register-and-retry), Tasks runs in memory.
The engine reports the same number for both sequences. Responses never
wait for a sync, and the app loses the data on restart.

Suppose Tasks uses a journal and two callers try to register `ada`.
Each uses a different *request key*, which identifies one write across
attempts. The second registration is already in the queue when the
first commits. The batch is below both [size and age limits](reference.md#settings),
so the writer runs the second registration before it syncs.

As in the third README call, the action sees the new account and
refuses with `UsernameTaken`. If the server sent the 409 immediately,
a crash could erase the account the second caller just learned about.

A worker uses the committed sequence as a *watermark*. The server
holds the response until the durable sequence reaches that number.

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

The client sends the same request key on each attempt in the
`Idempotency-Key` header.
The writer handles attempts in order. It rejects a key older than the
[retention period](reference.md#request-keys) with `RequestKeyExpired`
before looking for a record, even if the input matches.

If the key passes validation, the engine looks for a record.

- If the record matches the address and input, the engine returns the
  recorded outcome as a *replay*. The writer skips the action and its
  reactions and waits for the current committed sequence to become
  durable.
- If the address or input differs from the record, the server returns
  `RequestKeyReused`.
- If there is no record, the engine checks the [cutoff](reference.md#request-keys),
  the latest issue time among records it has removed. A key issued at
  or before the cutoff gives `RequestKeyExpired`. Otherwise the action
  can run. If the first attempt never reached the writer, for example,
  the retry can create the account and record the answer in one commit.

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
[`InvalidResponse`](reference.md#result-and-clienterror).

If the registration response is missing or invalid, retry with the
returned `requestKey` and the original input. If the key has expired,
check the outcome before using a new key. For writes without a key,
such as `login`, [check the outcome before repeating the write](reference.md#result-and-clienterror).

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
durable sequence. If the sequence has reached the watermark, the
callback runs immediately. Otherwise, `Release::advance` runs it when
the sequence catches up. The callback passes the outcome to the HTTP
handler without waiting for the socket.

The [group commit notes](../../../notes/engine/09-group-commit-and-parallel-reads.md)
describe the recovery guarantees behind the release rule.
