# Tasks HTTP and server reference

Look up a [request](#requests) by path, [retry a write](#retry-a-write)
with the [TypeScript client](#typescript-client) or configure
[server settings](#server-settings) with environment variables.

## Requests

Send a JSON object by `POST` with `Content-Type: application/json`.
Prefix each path in the tables with `/api`. Use `{}` for no fields.
You can omit an optional field or send `null`. Send integers in the
range −9007199254740991 to 9007199254740991 without fractions or
exponents. Times use nonnegative milliseconds since the Unix epoch.

The server returns a JSON object with HTTP 200 on success. On failure,
read the `error` field. Use IDs exactly as the server returns them.

### Missing task or wrong ID type

Run these requests while the temporary [Prepare notes](../README.md#prepare-notes)
server is still running with Alice's one finished task. If you stopped
it, start a new temporary board and repeat that example first.
`Tasking.Tasks~999` names a missing task. `Authenticating.Users~1`
identifies Alice.

```sh
api=http://localhost:8080/api
curl -sS -w '  %{http_code}\n' --json '{}' "$api/tasks/list"
curl -sS -w '  %{http_code}\n' --json '{"task":"Tasking.Tasks~999"}' "$api/tasks/get"
curl -sS -w '  %{http_code}\n' --json '{"task":"Authenticating.Users~1"}' "$api/tasks/get"
```

Curl prints each response and its status.

```text
{"tasks":[{"task":"Tasking.Tasks~1","stage":"Done"}]}  200
{"error":"TaskNotFound"}  404
{"error":"BadInput"}  400
```

A lookup of a missing `task` gives `TaskNotFound` (404).
Passing a user ID fails the type check with `BadInput`.

### Errors across routes

A *request key* identifies one write across attempts. If you use a key,
send one `Idempotency-Key` header per request. To [retry a write](#retry-a-write),
send the same key, path and input in a new request. The server replays
the answer if it still has a valid record. Reads ignore the header.
Login rejects it.

To generate a key, join the issue time in milliseconds since the Unix
epoch (no leading zeros), a dot and 16 to 64 random bytes in hexadecimal.
The server measures the retention period from the issue time.
The *cutoff* is the latest issue time among the keys the engine has
discarded. See [Request keys](../../../crates/transport-http/docs/reference.md#request-keys).

The table lists errors that can occur across routes. The sections
below list errors specific to each operation.

| Status | `error` | Cause |
| --- | --- | --- |
| 400 | `BadInput` | Invalid HTTP/1.1 `Host`, unsupported transfer coding, malformed JSON, over 16384 JSON values or input that fails validation. |
| 400 | `RequestKeyInvalid` | Multiple `Idempotency-Key` headers on one write, a malformed key, an issue time over five minutes ahead of server time or a key on login. |
| 401 | `Unauthorized` | Missing or expired session on a protected path. |
| 403 | `Forbidden` | Disallowed or repeated `Origin` header. |
| 404 | `NotFound` | Unknown HTTP path. |
| 405 | `MethodNotAllowed` | Wrong HTTP method for the path. |
| 408 | `RequestTimeout` | The server timed out reading the body. |
| 409 | `RequestKeyExpired` | The key is older than the retention period, or it has no record and its issue time is at or before the cutoff. |
| 409 | `RequestKeyReused` | The key matches a stored write with a different path or input. |
| 413 | `PayloadTooLarge` | The body exceeds `TASKS_BODY_LIMIT`. |
| 415 | `UnsupportedMediaType` | Missing, repeated or unsupported `Content-Type`. |
| 500 | `InternalError` | Server fault. Use `trace` to find the request in the server log. |
| 503 | `Unavailable` | The server cannot accept the request or the queue wait expired. The server sends `Retry-After: 1`. |

If the response includes `"committed":true`, the server has applied
the write. A dropped connection can leave the outcome unknown.

### Sessions

Register a username before login. Use 3 to 32 characters, starting
with an ASCII letter. The remaining characters can be ASCII letters,
digits, hyphens or underscores. Use 8 to 128 characters for the password.

Login sets the `__Host-tasks` cookie with `Secure`, `HttpOnly` and
`Path=/`. A new board uses a 24-hour session lifetime. Send the cookie
on requests that require a session. Supplying `session` in the JSON
body of such a request gives `BadInput`. A missing or expired session
gives `Unauthorized` (401) when the server runs the operation.
[Replaying a stored answer](#retry-a-write) skips the operation.

The account paths below show which calls start and end a session.
Registration and login are public. The other three require a session.

| Path | Input fields | Answer fields and effect |
| --- | --- | --- |
| `/auth/register` | `username`, `password` | `user`. Creates an account. |
| `/auth/login` | `username`, `password` | `user`. Starts a session. |
| `/auth/me` | `{}` | `user`, `username`, `email`. An absent address gives `null`. |
| `/auth/setEmail` | `email` (optional) | `user`. Omit `email` or pass `null` to clear the address. |
| `/auth/logout` | `{}` | `ok` is `true`. Ends the session and clears the cookie. |

Registration rejects a duplicate username with `UsernameTaken` (409).
Length or character errors give `UsernameInvalidLength`,
`UsernameInvalidChars` or `PasswordInvalidLength` (400). Login returns
`InvalidCredentials` (401) for an unknown username or a wrong password.

`/auth/setEmail` checks the trimmed, lowercased address for one `@`,
text on both sides and no internal whitespace. An invalid address gives
`InvalidEmail` (400). The profile keeps the original spelling. The mail
provider receives the trimmed, lowercased address.

### Tasks

The board keeps tasks in sequence order, including finished and canceled
tasks. `/tasks/list` and `/tasks/get` are public. All changes require a
session. Any signed-in user can change any task, subject to its stage.

Use `/tasks/list` to find IDs and `/tasks/get` to read one task's
details. Each change returns the task ID in `task`.

| Path | Input fields | Answer or change |
| --- | --- | --- |
| `/tasks/list` | `limit` (optional), `after` (optional) | `tasks` is an array of rows with `task` and `stage`. |
| `/tasks/get` | `task` | `title`, `assignee`, `dueAt`, `stage`, `doneAt`. Absent values give `null`. |
| `/tasks/add` | `title`, `dueAt` | Appends an `Open` task with no assignee. Schedules a reminder. |
| `/tasks/assign` | `task`, `assignee` | Sets the assignee to the given user ID. |
| `/tasks/finish` | `task` | Sets `stage` to `Done` and `doneAt` to the current time. |
| `/tasks/cancel` | `task` | Sets `stage` to `Canceled`. Leaves `doneAt` null. |
| `/tasks/moveBefore` | `task`, `before` | Moves `task` immediately before the other task. Giving the same ID twice leaves the order unchanged. |

For the next page, pass the last task ID from the previous page as
`after`. The server starts after that task in the current board order.
An unknown task ID here gives an empty array. Omit `after` or pass
`null` to start at the beginning.

`limit` caps the number of rows. Use a nonnegative integer. Zero gives
no rows. Omit `limit` or pass `null` for all remaining rows.

Assign, finish and cancel require `Open`. Otherwise the action refuses
with `NotOpen` (409). Finish and cancel remove any pending reminder.
An unknown assignee gives `AssigneeNotFound` (404). An unknown `before`
gives `BeforeNotFound` (404).

### Tags

A tag groups tasks under a shared label. Tag names are unique.
`/tags/forTask` and `/tags/tasks` are public. Changes require a session.
Use the ID from `/tags/create` to apply the tag to tasks.

| Path | Input fields | Answer |
| --- | --- | --- |
| `/tags/create` | `name` | `tag`, the new tag ID |
| `/tags/add` | `task`, `tag` | `task` |
| `/tags/remove` | `task`, `tag` | `task` |
| `/tags/forTask` | `task` | `tags`, an array of rows with `tag` and `name` in application order |
| `/tags/tasks` | `tag` | `tasks`, an array of task IDs in no specified order |

Creating a duplicate name gives `TagAlreadyExists`. Applying a tag
twice gives `TagAlreadyApplied`. Removing a tag that the task lacks
gives `TagNotApplied`. Each error has status 409.

An unknown tag ID gives `TagNotFound` (404) on add or remove. On
`/tags/tasks` it gives an empty array.

### Bookmarks and flags

A bookmark saves a task to the signed-in user's private list. A flag
reports a concern about a task. `reason` accepts any string, including
an empty string, subject to the request body limit.

Any signed-in user can accept (`Upheld`) or reject (`Dismissed`) all open
flags on a task. Both decisions remove the task from `/flags/open` and
leave the task unchanged. Users can then flag the same task again.

Only `/flags/open` is public among these paths. In the answers, `item`
and `target` both hold task IDs.

| Path | Input fields | Answer or change |
| --- | --- | --- |
| `/bookmarks/save` | `task` | `bookmark`, the new bookmark ID |
| `/bookmarks/unsave` | `task` | `task` |
| `/bookmarks/list` | `{}` | `saved`, an array of rows with `item` and `savedAt`, newest first |
| `/flags/raise` | `task`, `reason` | `flag`, the new flag ID |
| `/flags/open` | `{}` | `targets`, an array of rows with `target` and `count`, highest count first |
| `/flags/uphold` | `task` | Returns `task`. Moves all open flags on it to `Upheld`. |
| `/flags/dismiss` | `task` | Returns `task`. Moves all open flags on it to `Dismissed`. |

A user can have one bookmark and one open flag per task. Duplicates
give `BookmarkAlreadyExists` or `FlagAlreadyExists` (409). Removing a
missing bookmark gives `BookmarkNotFound` (404). Upholding or dismissing
flags when none are open gives `NoOpenFlags` (404).

## TypeScript client

[`transport-http`](../../../crates/transport-http/README.md) generates
[`client.ts`](../client.ts) from the app's HTTP contract. It lists the
input, answer and error types for each path.

`createClient()` uses same-origin credentials by default. Both
`client.call(path, input)` and `client.requests[path](input)` add
`/api` to the paths in the tables. Await the result. Read `value`
when `ok` is `true` and `error` otherwise.

### Retry a write

For writes except login, the client sends a [request key](#errors-across-routes)
in the `Idempotency-Key` header. It generates a key unless you supply
one. On network failure it makes up to three attempts with the same
key. Canceling the call stops retries.

Keep the key private. The server stores the answer when it commits
the write. On a retry it checks the key, path and input before running
the operation. It excludes the session cookie from the match. Anyone
with the same key, path and input can therefore retrieve the stored
answer without the cookie. The client marks a replay with `replayed: true`.
See the [retry tests](../tests/file_server/request_keys.rs).

In this variant of [Prepare notes](../README.md#prepare-notes), Alice
signs in to an empty board through a browser app that serves `/api`
on the same origin. The app compiles this module and `client.ts`
side by side as ES2022 modules.

`dueAt` requires `Millis`, a number with a TypeScript type marker.
The `millis` helper checks for a nonnegative safe integer before
applying that marker. Both calls use the same typed input and key.
The third argument is an optional `AbortSignal` for canceling the call.
`undefined` means no signal.

```ts
import { createClient, createRequestKey } from "./client.js";
import type { Millis, Requests } from "./client.js";

function millis(value: number): Millis {
  if (!Number.isSafeInteger(value) || value < 0) {
    throw new RangeError("Invalid time");
  }
  return value as Millis;
}

const client = createClient();
const path = "/tasks/add";
const input: Requests[typeof path]["input"] = {
  title: "Prepare notes",
  dueAt: millis(4102444800000),
};
const key = createRequestKey();

const first = await client.call(path, input, undefined, key);
if (!first.ok) throw new Error(first.error);
console.log(first.value.task);

const retry = await client.call(path, input, undefined, key);
if (!retry.ok) throw new Error(retry.error);
console.log(retry.value.task, "replayed", retry.replayed === true);
```

The second call replays the first answer. Both return the same task ID.

```text
Tasking.Tasks~1
Tasking.Tasks~1 replayed true
```

If `NetworkError` or `InvalidResponse` leaves a write's outcome unknown,
look for `requestKey` in the error result. If present, retry with
`client.call(path, input, undefined, requestKey)` using the original
path and input.

### When a key expires

`RequestKeyExpired` means the server cannot replay the result. A new
key would start a separate write. For example, if Alice loses the
answer to `/tasks/add`, sending it again with a new key could add a
second copy of *Prepare notes*.

1. Read `/tasks/list` to find candidate task IDs.
2. Check each candidate's title and deadline with `/tasks/get`.

Neither request returns the creator or the original request key. Even
if just one task matches, another user could have added it.

- If you can identify Alice's task independently, use its ID.
- If the outcome is still unknown, stop. A new key risks a duplicate.
- If you can confirm the add did not commit, call `client.call(path, input)`
  to send the write with a new key.

## Server settings

[`tasks-serve`](../src/bin/serve.rs) reads these environment variables
at startup. Choose either `TASKS_DATA_DIR` or `TASKS_IN_MEMORY=1`.
`TASKS_IN_MEMORY` and `TASKS_CREATE_STORE` each accept `1`. Leave
either variable unset to disable it. A value of `0` is an error.

These settings control where the server keeps the board and reminder
files. A [store](../README.md#keep-the-board-between-runs) keeps the
board on disk across restarts.

| Variable | Value or default |
| --- | --- |
| `TASKS_DATA_DIR` | Store directory. Requires an existing store unless creation is enabled. |
| `TASKS_CREATE_STORE` | Set to `1` with `TASKS_DATA_DIR` to create a store if missing. |
| `TASKS_IN_MEMORY` | Set to `1` for a temporary board. Leave `TASKS_DATA_DIR` and `TASKS_CREATE_STORE` unset. |
| `TASKS_MAIL_DIR` | Directory for reminder files. Defaults to `mail` under the store. Must differ from the store itself. |
| `TASKS_SNAPSHOT_LOG_BYTES` | Positive byte threshold for a [background snapshot](how-it-runs.md#what-survives-a-restart). Defaults to `64000000` with a store. |

With `TASKS_IN_MEMORY=1`, the [file provider](../src/drivers/file.rs)
creates a private mail directory for each run. Creation fails if the
path in `TASKS_MAIL_DIR` already exists. Leave it unset for a random
directory under the system temporary directory. The server leaves
the mail files on disk when it exits.

An origin consists of the scheme, host and any nondefault port. Use
a lowercase HTTP or HTTPS scheme and host with no trailing slash. If
a request includes an `Origin` header, the server checks it against
the public origin and any additional origins in these settings.

| Variable | Default | Meaning |
| --- | --- | --- |
| `TASKS_BIND` | `127.0.0.1:8080` | Listening IP address and port |
| `TASKS_PUBLIC_ORIGIN` | `http://localhost:8080` | Public origin |
| `TASKS_ALLOWED_ORIGINS` | Empty | Additional origins, separated by commas |

If the list includes an origin other than the public origin, the server
allows cross-origin credentials and changes the cookie from
`SameSite=Strict` to `SameSite=None`. For cross-origin calls, set
`credentials` to `"include"` in `createClient`.

With a store, the server waits for a journal sync before returning
HTTP 200 for a write. A sync flushes changes to disk. In memory,
even writes that return 200 disappear on exit.

The server can group several writes in one sync. After processing
each write, it checks the count and age thresholds below. It syncs
when it reaches either threshold or the write queue empties. A long
write can delay the check past the age threshold.

The [HTTP server](../../../crates/transport-http/src/lib.rs) supplies
these defaults. Variables ending in `_MS` take milliseconds.

| Variable | Default | Controls |
| --- | --- | --- |
| `TASKS_BODY_LIMIT` | 1048576 | Maximum request body bytes |
| `TASKS_CONNECTION_LIMIT` | 128 | Concurrent connections |
| `TASKS_READER_THREADS` | Available parallelism minus one, minimum one | Threads for reads |
| `TASKS_QUEUE_SIZE` | 64 | Capacity of the read queue and of the write queue |
| `TASKS_HEADER_TIMEOUT_MS` | 5000 | Reading headers |
| `TASKS_BODY_TIMEOUT_MS` | 10000 | Reading a body |
| `TASKS_QUEUE_TIMEOUT_MS` | 30000 | Waiting for a worker to start a request |
| `TASKS_RESPONSE_TIMEOUT_MS` | 30000 | Writing a response |
| `TASKS_COMMIT_BATCH_WRITES` | 64 | Write count that triggers a journal sync |
| `TASKS_COMMIT_BATCH_MS` | 10 | Age threshold for the oldest unsynced write |
| `TASKS_REQUEST_KEY_RETENTION_MS` | 86400000 | Request key retention period |
