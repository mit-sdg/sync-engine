# Tasks

Tasks is a team task board built with the Rust sync-engine. Anyone can
read the board over HTTP. Signed-in users can assign and reorder tasks,
mark them done and keep private bookmarks.

## Run the server

Use Unix, Rust 1.100 and a C compiler. The build compiles native code
that the parser uses to check its stack space. The example uses curl
with `--json` support.

Run the Cargo commands from the workspace root. Start a temporary board
in one terminal.

```sh
TASKS_IN_MEMORY=1 cargo run --quiet -p tasks --bin tasks-serve
```

The server prints a warning to standard error and its address to standard
output.

```text
Warning: TASKS_IN_MEMORY=1, tasks writes are temporary
Tasks listening on 127.0.0.1:8080
```

`TASKS_BIND` sets the listening address. `TASKS_PUBLIC_ORIGIN` sets the
browser origin the server accepts, by default `http://localhost:8080`.
See [server settings](docs/reference.md#server-settings) for other
origins and limits.

## Prepare notes

Alice registers, signs in and adds a task. The first add leaves out the
deadline on purpose. The second supplies `dueAt` in milliseconds since
the Unix epoch. Only the second creates a task.

A *concept* owns data and the operations on it. IDs have the form
`Concept.Set~n`. For example, `Tasking.Tasks~1` identifies the first
task that the Tasking concept adds to its Tasks collection. Moving a
task on the board leaves its ID unchanged.

Run the block once on an empty board. Alice gets the first user ID
(`Authenticating.Users~1`), and the script uses the first task's ID.
On a second run, registration fails because `alice` is taken.

Login sets the `__Host-tasks` cookie. The server uses it to identify Alice.
Curl sends this `Secure` cookie over HTTP on `localhost`. Keep that host
throughout. If you switch to `127.0.0.1` after login, curl omits the cookie
and changes fail with `Unauthorized` (401).

In a second terminal, run the block below. `tasks_post` saves the cookie
in a temporary file and prints the path, JSON response and HTTP status.

```sh
jar=$(mktemp)
tasks_post() {
  printf '%s  ' "$1"
  curl -sS -b "$jar" -c "$jar" -w '  %{http_code}\n' \
    --json "$2" "http://localhost:8080/api$1"
}

account='{"username":"alice","password":"demo-password"}'
tasks_post /auth/register "$account"
tasks_post /auth/login "$account"

tasks_post /tasks/add '{"title":"Prepare notes"}'
tasks_post /tasks/add '{"title":"Prepare notes","dueAt":4102444800000}'

task='{"task":"Tasking.Tasks~1"}'
tasks_post /tasks/get "$task"
tasks_post /tasks/finish "$task"
tasks_post /tasks/list '{}'
tasks_post /tasks/finish "$task"
rm "$jar"
```

Compare the two adds and the two attempts to finish the task.

```text
/auth/register  {"user":"Authenticating.Users~1"}  200
/auth/login  {"user":"Authenticating.Users~1"}  200
/tasks/add  {"error":"BadInput"}  400
/tasks/add  {"task":"Tasking.Tasks~1"}  200
/tasks/get  {"title":"Prepare notes","assignee":null,"dueAt":4102444800000,"stage":"Open","doneAt":null}  200
/tasks/finish  {"task":"Tasking.Tasks~1"}  200
/tasks/list  {"tasks":[{"task":"Tasking.Tasks~1","stage":"Done"}]}  200
/tasks/finish  {"error":"NotOpen"}  409
```

`BadInput` means the server rejected the incomplete request. With the
deadline in place, the app creates an `Open` task and schedules a
reminder. Finishing it sets `stage` to `Done`, records the completion
time in `doneAt` and cancels the pending reminder. The task stays on
the board.

An *action* is an operation that can change data. A *refusal* is an
error an action returns when a rule prevents the change. The finish
action refuses the second attempt with `NotOpen` because it requires
an open task.

To try the [ID examples](docs/reference.md#missing-task-or-wrong-id-type),
leave this server running until you finish those requests.

## Keep the board between runs

Stop the temporary server with Ctrl-C. Its tasks disappear on exit.

A *store* is the directory where the server keeps the board on disk.
It contains a *journal*, the record of changes the server reads at
startup. `TASKS_CREATE_STORE=1` lets the server create a missing store.
To reopen a store, omit that setting so a wrong path fails.

A *schema* describes the structure of the stored data. If you have a
store with an older schema, [preview the migration](docs/how-it-runs.md#check-a-migration)
before starting the server.

```sh
TASKS_DATA_DIR="$PWD/tasks-store" TASKS_CREATE_STORE=1 \
  cargo run --quiet -p tasks --bin tasks-serve
```

The server logs the store path to standard error and prints this line
to standard output.

```text
Tasks listening on 127.0.0.1:8080
```

The server writes reminder emails as JSON files under `tasks-store/mail/`.
It sends no email over the network.

## How the board uses the engine

[Authenticating](app/concepts/Authenticating.concept)
owns Alice's account. Sessioning keeps her signed in and Profiling
stores her email address.

[Tasking](app/concepts/Tasking.concept) owns the ordered tasks.
Tagging groups tasks by label, Bookmarking keeps private lists and
Flagging records concerns about tasks. Timing schedules reminders
and Mailing queues emails.

A *parameter* names a type the app supplies to a concept. For example,
[Tasks.app](app/Tasks.app) supplies `Authenticating.User` for Tasking's
`Assignee` parameter. Alice's user ID can therefore identify an assignee.

Follow the arrows from each ID to see which concepts can use it. The
labels name their parameters. The highlighted Bookmarking example needs
both IDs to record who (`User`) saved which task (`Item`).

![Authenticating.Users~1 goes to Sessioning, Profiling, Bookmarking and Flagging as User and to Tasking as Assignee. Tasking.Tasks~1 goes to Tagging and Flagging as Target, Bookmarking as Item, Timing as Subject and Mailing as Key. Bookmarking receives both IDs.](docs/images/shared-ids.svg)

A *composition* connects operations across concepts. The
[reminder composition](app/compositions/reminders.composition) defines
a *reaction*, a rule that runs when an action succeeds. When Alice
finishes her task, the reaction asks Timing to cancel its reminder.

At build time, [codegen](../../crates/codegen/README.md) generates Rust
traits for the operations and Rust functions for the requests and
reactions. [Handwritten Rust](src/tasking/mod.rs) implements the task
operations.

At run time, [transport-http](../../crates/transport-http/README.md)
passes the HTTP request to the app. The [engine](../../crates/engine/README.md)
groups the request and its reactions into one *flow*. It commits the
task change and the reminder change together. With a store,
[persistence](../../crates/persistence/README.md) writes the changes
to the journal.

[How Tasks runs](docs/how-it-runs.md) follows the same task through
the app and shows [how to trigger a reminder](docs/how-it-runs.md#a-reminder-for-alice).
The [reference](docs/reference.md) covers HTTP requests, server settings
and the optional [TypeScript client](docs/reference.md#typescript-client).

## Development

These workspace commands run the [tests](tests/) and build the Rust
documentation. The last column shows excerpts from the output.

| Command | Coverage | Sample output |
| --- | --- | --- |
| `cargo test -p tasks` | [Recovery after five process kills](tests/file_server/crash.rs), [reads during writes](tests/file_server/parallel.rs), [paused journal sync](tests/file_server/paused_sync.rs) and [write retries](tests/file_server/request_keys.rs) | `test crash::acknowledged_writes_survive_5_kills ... ok` |
| `cargo doc -p tasks --no-deps` | Rust API documentation in `doc/tasks/index.html` under the target directory | `Documenting tasks v0.1.0` |
| `cargo test -p tasks --test file_server -- --ignored acknowledged_writes` | Recovery of acknowledged writes after 30 and 300 process kills under concurrent HTTP load | `test crash::acknowledged_writes_survive_30_kills ... ok` |

Allow about 25 minutes for the long recovery tests. The 30-kill
test alone takes about 72 seconds on the test machine.

A *change set* records one flow's changes in the journal. A *snapshot*
saves the state at one point in the journal. The
[scale test](tests/file_server/scale.rs) measures startup with a million
change sets, snapshot size and the time to append changes and flush
them to disk.

```sh
cargo test --release -p tasks --test file_server scale::release_scale -- --ignored --nocapture
```

This sample run takes 25 seconds after compilation. Times vary by machine.

```text
Built 1000000 change sets (183508674 log bytes) in 8.929444484s
Launch to readiness 3.500085217s; snapshot 94092 bytes; snapshot saved at sequence 1000000, build 2683.591 ms, rollover 13.378 ms, lag 0 sequences
Append + sync under four concurrent HTTP clients (1000 flows): p50 5.796728ms, p95 13.653125ms, p99 23.463519ms, max 177.646592ms
```

### Refresh the expected files

Each test below compares generated output with one file. For example,
if the generated client differs from `client.ts`, the test reports this
line with `UPDATE_EXPECTED` unset.

```text
test client_matches_the_snapshot ... FAILED
```

After a deliberate change to compositions or the HTTP contract, run
this command to rewrite all three files.

```sh
UPDATE_EXPECTED=1 cargo test -p tasks --test compositions --test client --test generated_runtime
```

Use the table to find the file each test writes. Review all three diffs.

| Test output | File |
| --- | --- |
| `test client_matches_the_snapshot ... ok` | [TypeScript client](client.ts) |
| `test compositions_check_and_match_the_flow_tree ... ok` | [Flow description](app/Tasks.flow) |
| `test request_wire_shapes_match_the_snapshot ... ok` | [Request shapes](tests/fixtures/request-shapes.txt) |
