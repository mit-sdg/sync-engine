# Tasks

Tasks is the Rust sync-engine's example app. It is a small team task board
with an ordered task list, assignees, due dates, tags, private bookmarks,
and flags. It demonstrates SSF concepts, compositions, generated Rust and
TypeScript interfaces, HTTP, file journals, migrations, and background drivers.

`app/Tasks.app` binds the concepts. Authenticating and Sessioning establish
the caller's identity, and Profiling stores an optional email address.
Tasking owns the board. Tagging, Bookmarking, Flagging, and Timing refer
to Tasking's task identities. Adding a task schedules a reminder.
Finishing or canceling it removes the timer. The driver delivers a due
timer once, and the same flow queues mail if the task is open and its
assignee has an email address. The mail driver writes to a file spool,
with retries and a stable key for each message generation.

## Run the server

From the workspace root, create a persistent store and its mail spool.

```sh
TASKS_DATA_DIR="$PWD/tasks-store" TASKS_CREATE_STORE=1 \
  cargo run -p tasks --bin tasks-serve
```

Omit `TASKS_CREATE_STORE` when reopening the store. Use `TASKS_IN_MEMORY=1`
for a temporary demo. The default listener is `127.0.0.1:8080`. Set
`TASKS_BIND` and `TASKS_PUBLIC_ORIGIN` when serving at a different address.

Requests are JSON POSTs under `/api`. Register through `/auth/register` and
log in through `/auth/login`. The generated `client.ts` sends the session
cookie for authenticated requests. The cookie uses `Secure`.

| Requests | Paths under `/api` |
| --- | --- |
| Account | `/auth/register`, `/auth/login`, `/auth/logout`, `/auth/me`, `/auth/setEmail` |
| Task board | `/tasks/add`, `/tasks/assign`, `/tasks/finish`, `/tasks/cancel`, `/tasks/moveBefore`, `/tasks/get`, `/tasks/list` |
| Tags | `/tags/create`, `/tags/add`, `/tags/remove`, `/tags/forTask`, `/tags/tasks` |
| Bookmarks | `/bookmarks/save`, `/bookmarks/unsave`, `/bookmarks/list` |
| Flags | `/flags/raise`, `/flags/uphold`, `/flags/dismiss`, `/flags/open` |

Task, tag, and open-flag reads are public. Board changes and flag
decisions require a signed-in team member. Bookmark reads use the caller's
account. A task's `dueAt` is a Unix timestamp in milliseconds.
`/tasks/list` accepts optional `limit` and `after` (a task ID) in board
order. The private timer and mail requests are served to drivers.

## Verify the example

```sh
cargo test -p tasks
cargo test -p tasks --test file_server -- --ignored acknowledged_writes
cargo test --release -p tasks --test file_server scale::release_scale -- --ignored --nocapture
```

The default file-server suite covers five process kills, reads concurrent
with writes, paused sync, keyed retries, and timer and outbox behavior.
The scripted workload compares wire answers and stored state across the
in-process, restart, background snapshot, and HTTP paths.

Schema `0001` stored tasks as a set and sessions with raw tokens. The
`0002` migration orders tasks by their existing identities and hashes
tokens while preserving sessions and pending reminders. The tests reopen
a fixture journal from `0001` and check the migrated state. Inspect a
store's migration before starting the server.

```sh
cargo run -p tasks --bin tasks-serve -- verify --migrate /path/to/store
```

Regenerate the flow description and TypeScript client after a composition
or HTTP contract change.

```sh
UPDATE_EXPECTED=1 cargo test -p tasks --test compositions --test client --test generated_runtime
```
