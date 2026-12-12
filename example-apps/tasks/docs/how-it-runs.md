# How Tasks runs

In [Prepare notes](../README.md#prepare-notes), Alice finishes her task
before its deadline. How does one [request](../README.md#how-the-board-uses-the-engine)
change the board and cancel the reminder? In [A reminder for Alice](#a-reminder-for-alice),
Alice leaves the task open to see when the server sends an email.

## What changes when Alice finishes a task?

The board lists each task's ID and `stage`. To see the completion time
as well, read the task with `/api/tasks/get`. Before Alice finishes
`Tasking.Tasks~1`, the server returns `null` for `doneAt`.

```json
{"title":"Prepare notes","assignee":null,"dueAt":4102444800000,"stage":"Open","doneAt":null}
```

After completion, the same request shows `Done` and the time Alice
finished the task in milliseconds since the Unix epoch.

```json
{"title":"Prepare notes","assignee":null,"dueAt":4102444800000,"stage":"Done","doneAt":1797053450849}
```

The [Tasking concept](../app/concepts/Tasking.concept) describes the
board in Simple State Form (SSF). This excerpt contains the declarations
that determine which tasks have a completion time.

```text
state
  a seq of Tasks with
    a Title
    an optional Assignee
    a dueAt Time
    a Stage that is Open, Done, or Canceled

  a set of Done Tasks with
    a doneAt Time
```

A `seq` keeps tasks in order. SSF derives the field name `stage` from
`a Stage`. The list of possible values is a *classification*. Each
value selects a subset of tasks called a *stage*. For example, every
task with `stage` equal to `Done` belongs to `Done Tasks`.

The declaration `a set of Done Tasks with` adds `doneAt` to those same
tasks in the sequence. Finishing a task preserves its ID and position.
See the [SSF reference](../../../notes/ssf/reference.md) for the general
rules for subsets.

The build generates `tasks::tasking::TaskStage` in `tasking.rs` under
Cargo's output directory (`OUT_DIR`). The [Tasking module](../src/tasking/mod.rs)
includes that file. Only the `Done` case holds a time. `values::Time`
represents milliseconds since the Unix epoch.

```rust
pub enum TaskStage {
    Open,
    Done { done_at: values::Time },
    Canceled,
}
```

A *query* reads data. Each result is a *row* with the fields listed
in parentheses after the colon. The [request for one task](../app/compositions/tasks.composition)
uses these two Tasking queries.

```text
  getTask(Task) : (Title, assignee: optional Assignee, dueAt: Time, stage: Stage)
    Answers the task's details.

  getDoneAt(Task) : optional (doneAt: Time)
    Answers when the task was done, or no row if it isn't done.
```

For an existing task, `getTask` returns one row even if `assignee` is
absent. The `optional` outside the parentheses in `getDoneAt` applies
to the whole row. For an open or canceled task, the query returns no
row and the request puts `null` in `doneAt`.

## Who can change a task?

Anyone can read a task. To add one, Alice needs a session.
[Authenticating](../app/concepts/Authenticating.concept) checks her
password at login. [Sessioning](../app/concepts/Sessioning.concept)
creates a random token and stores its hash with her user ID and the
expiry time. The HTTP server puts the token in a cookie.

The [add request](../app/compositions/tasks.composition) takes `session`
from the cookie and `title` and `dueAt` from the JSON body. The
[HTTP contract](../src/lib.rs) adds `/api` to the path after `at`.

[`activeUser`](../app/compositions/accounts.composition) is a *view*,
a named way to read data that requests can reuse. It calls
`Sessioning.getUser` to look up the token's hash and returns a user
only while the session is valid.

```text
request addTask(session, title, dueAt) at "/tasks/add"
  check exists activeUser(session) otherwise Unauthorized
  task = Tasking.add(title, dueAt)
  answer (task)
```

The `check exists` line requires a row from the view. If the view
returns none, `otherwise` ends the request with `Unauthorized`. On
success, the `Tasking.add` action appends an open task with no assignee.
The request names the returned ID `task` and sends it back to Alice
with `answer (task)`.

## How does the reminder follow the task?

The server looks up the assignee's email address when it processes
the deadline. Alice can assign the task any time before that lookup.
The app schedules a reminder even for an unassigned task.

[Timing](../app/concepts/Timing.concept) calls a scheduled event a
*job*. Its `subject` identifies the task. Its `topic` says what to do
when the job comes due. The pair identifies one job, so scheduling the
same subject and topic again replaces its `scheduledFor` time.

These [reactions](../app/compositions/reminders.composition) run in
the same flow as the request that changes the task. The `when` line
names the action that triggers the reaction. With `or`, either action
can trigger it. In `Tasking.add(dueAt) : (task)`, `dueAt` selects an
input and `task` names the output. A `where` clause must find a match
for `then` to run.

```text
constant reminderTopic = "task reminder"

reaction ScheduleReminder
  when Tasking.add(dueAt) : (task)
  then Timing.schedule(subject: task, topic: reminderTopic, at: dueAt)

reaction CancelReminder
  when Tasking.finish(task) or Tasking.cancel(task)
  where job = Timing.getJob(subject: task, topic: reminderTopic)
  then Timing.cancel(job)
```

Each half of the picture shows the result of one flow. The `1` on the
left marks the task's position on the board. In the top half,
`ScheduleReminder` copies the task ID into `subject` and passes `dueAt`
as the `at` argument that Timing stores in `scheduledFor`. Below,
`CancelReminder` removes the job while the task stays first.

![After add, Tasking.Tasks~1 is first and Open with dueAt 4102444800000, and ScheduleReminder has passed the task as subject and dueAt as at, creating Timing.Jobs~1 with the same time as scheduledFor. After finish, the task is still first and is Done with a doneAt time, and CancelReminder has removed the job.](images/reminder-flows.svg)

The second finish fails before `CancelReminder` can run.
`Tasking.finish` requires `Open` and refuses with `NotOpen`.

## What happens when the deadline arrives?

A *driver* makes requests in the background. Tasks has two drivers.
The timing driver processes due jobs. The mail driver delivers queued
messages. Both use [private requests](../app/compositions/drivers.composition)
that the server accepts only from inside the process.

The timing driver checks due jobs in `scheduledFor` order. For each
one, it calls the private request `timerDue`. The string `"timing due"`
identifies that request inside the server.

```text
request timerDue(job) at "timing due"
  Timing.due(job)
  answer (job)
```

`Timing.due` checks the deadline, removes the job and returns its
subject and topic. The `MailReminder` reaction names the subject `task`
and checks who should receive the message.

```text
reaction MailReminder
  when Timing.due() : (subject: task, topic)
  where
    topic is reminderTopic
    task in Tasking.Tasks
    details = Tasking.getTask(task)
    details.stage is Open
    assignee = details.assignee
    email = Profiling.getEmail(assignee)
  then
    Mailing.enqueue(key: task, recipient: mailRecipient(email), subject: reminderSubject(details.title),
        text: reminderText(details.title), html: reminderHtml(details.title))
```

For an open task with an assignee and an email address,
[Mailing](../app/concepts/Mailing.concept) queues a message in the
same flow that removes the job. The [Rust functions](../src/computing.rs)
in `then` prepare the recipient and message content.

If the assignee or email address is missing, the flow removes the job
without queuing a message. Assigning the task after that point sends
nothing. Only adding a task schedules a job.

If Alice finishes the task after `Timing.due` removes the job,
`Timing.getJob` finds no match. The `where` clause skips cancellation,
so Alice can finish the task and any queued message stays in Mailing.

### A reminder for Alice

In this variant, Alice assigns *Prepare notes* to herself and leaves it
open. The mail driver passes the message to the *file provider*, which
writes a JSON file to the store's `mail` directory.

Stop any server on port 8080. Use the workspace root in both terminals.
Start a new store in the first terminal. `mkdir` prevents reuse of a
board where the username or IDs might already be taken. If `alice-demo`
exists, choose another directory name throughout this example.

```sh
mkdir alice-demo &&
  TASKS_DATA_DIR="$PWD/alice-demo/store" TASKS_CREATE_STORE=1 \
  cargo run --quiet -p tasks --bin tasks-serve
```

Wait for this line on standard output.

```text
Tasks listening on 127.0.0.1:8080
```

Run the whole block in the second terminal so the assignment reaches
the server before the deadline, about ten seconds after `date` runs.
Use curl with `--json` support and keep `localhost` for the login cookie.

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
tasks_post /auth/setEmail '{"email":"alice@example.test"}'
due=$(( ($(date +%s) + 10) * 1000 ))
tasks_post /tasks/add "{\"title\":\"Prepare notes\",\"dueAt\":$due}"
tasks_post /tasks/assign '{"task":"Tasking.Tasks~1","assignee":"Authenticating.Users~1"}'
rm "$jar"
```

Check that the assignment succeeds for Alice's task.

```text
/auth/register  {"user":"Authenticating.Users~1"}  200
/auth/login  {"user":"Authenticating.Users~1"}  200
/auth/setEmail  {"user":"Authenticating.Users~1"}  200
/tasks/add  {"task":"Tasking.Tasks~1"}  200
/tasks/assign  {"task":"Tasking.Tasks~1"}  200
```

Wait about 12 seconds after assignment. List the delivery file and
read its contents.

```sh
ls alice-demo/store/mail/*.json
cat alice-demo/store/mail/*.json
```

The filename identifies the message. Its prefix varies by store.
The email contains the task title in the subject and body. The task ID
stays in Mailing.

```text
alice-demo/store/mail/9564c36deb806d3c4fd187584af8ede8-Mailing.Messages~1-1.json
{"recipient":"alice@example.test","subject":"Task due: Prepare notes","text":"Your task is due: Prepare notes","html":"<p>Your task is due: Prepare notes</p>"}
```

If the file is missing, check the five responses and the server log.
If the job ran before assignment, repeat the example with a fresh
directory and a longer delay. Stop the server with Ctrl-C when finished.

## Can a retry write two files?

The mail driver uses the private request `mail claim` to reserve a
`Queued` message for delivery. Each claim increments its `attempts`
counter and sets its stage to `Attempting`.

- On success, `mail sent` records `Sent`. Retries stop.
- On a provider error, `mail failed` records `Failed`. After 60 seconds
  the driver can claim the message again, returning it to `Attempting`.
  Mailing keeps retrying until success or until the counter reaches
  `usize::MAX`, the largest count the server can store.
- If the server crashes before recording the result, the restarted
  driver can claim the message 60 seconds after the interrupted claim.

The file provider uses the *delivery key* as the filename and adds
`.json`. The first 32 hexadecimal digits in Alice's filename are the
*store ID*, a random identifier that persists across restarts.
`Mailing.Messages~1` identifies the message. The final `1` is its
*generation*, the version of the message to deliver.

Mailing uses the task ID to find an existing message when queuing a
reminder. Replacing a `Queued` message keeps its generation. Replacing
an `Attempting`, `Failed` or `Sent` message starts the next generation
with zero attempts. Retrying the same generation keeps the delivery key.

The picture shows why one delivery file can have two log entries.
The server crashes after the first `send`, before `mail sent`. The
top row tracks the message's stage and claim count. The next two rows
show the provider appending the same key twice to the `mail/attempts`
log file and keeping the first `.json` file. The key at the bottom
uses an abbreviated store ID.

![Mailing.Messages~1 goes from Queued to Attempting with attempts 1. The send logs the key in mail/attempts and creates key.json, then the process crashes. Sixty seconds after the first claim, a second claim gives attempts 2. The second send logs the same key again and keeps the file, and mail sent records Sent. The key is the store ID, the message and generation 1.](images/mail-retry.svg)

A replacement [mail provider](../src/drivers/mail.rs) must recognize
repeated keys to avoid duplicate deliveries. The mail driver runs
eight worker threads called *senders*. Each calls `send` with a
10-second deadline. The provider must enforce that deadline. The driver
cannot interrupt a blocked sender or give it another message until
`send` returns. If all eight block, delivery stalls.

## What survives a restart?

With a store, the server recovers the board, sessions, jobs and
messages from the journal. Each file whose name starts with `log-`
holds part of the journal, called a *log segment*. When the server
switches to a new segment, it can build a *snapshot* in the background
from the closed segments. Recovery can load the saved state and replay
the later changes. The [replay test](../tests/file_server/replay.rs)
compares answers and state across in-memory runs, restarts, background
snapshots and HTTP.

### Check a migration

A *migration* converts stored data to the schema the app expects.
Schema [`0001`](../schema/0001.json) stores tasks as an unordered set.
Schema [`0002`](../schema/0002.json) uses a `seq` so the board can keep
the order users choose. The [migration](../src/migrations.rs) gives
the sequence an initial order by sorting the numbers after `~`, so
`~2` precedes `~10`. It also replaces each session token with its
SHA-256 hash and preserves the user ID, expiry and pending reminders.

Preview the migration from the workspace root. This command uses the
[test store](../tests/fixtures/v1-store/) and selects three counts.
The preview converts the data in memory and checks that the app can
rebuild the state under the current schema. It leaves the files untouched.

```sh
store=example-apps/tasks/tests/fixtures/v1-store
cargo run --quiet -p tasks --bin tasks-serve -- verify --migrate "$store" |
  grep -E '^(Before|After|Sessioning.Sessions:|Tasking.Tasks:|Timing.Jobs:)'
```

The counts stay the same. The migration adds an order to the tasks
and changes a field on each session. It keeps all the rows.

```text
Before
Sessioning.Sessions: 1
Tasking.Tasks: 2
Timing.Jobs: 2
After
Sessioning.Sessions: 1
Tasking.Tasks: 2
Timing.Jobs: 2
```

The preview omits field values and task order. The
[migration tests](../tests/file_server/migrations.rs)
check the order and next ID, and the [session tests](../tests/file_server/sessions.rs)
check that an unexpired token still works.

If a server is using your store, stop it to release its exclusive
lock before running the preview. For example, previewing
`alice-demo/store` while Alice's server runs gives this error.

```text
Tasks server failed: alice-demo/store/LOCK is locked by another process
```

Substitute your store directory for the test path to preview it.
Omit the pipe and `grep` to see all counts.

At startup the server copies the original journal to
`before-migration-N` in the store before it applies the migration.
`N` is the last commit number before migration. Keep the backup
private. A `0001` backup can contain plaintext session tokens.

## Changing Tasks

[`build.rs`](../build.rs) calls `codegen::build_app` to check the app
files and generate Rust in `OUT_DIR`. For each concept, the build
generates two traits, `Actions` for changes and `Queries` for reads.
The [Tasking module](../src/tasking/mod.rs) implements both. The
generated `tasks::generated::App` type is specific to Tasks. It exposes
the requests as Rust methods.

For in-process calls, [`tasks::start`](../src/lib.rs) creates an
in-memory board. The [generated call tests](../tests/generated_runtime.rs)
call `add_task` and `finish_task` and use `next_timer` to check when
the next job is due. The drivers run only when the server starts them.

For HTTP, pass the start function, the HTTP contract and both drivers
to `transport_http::serve`. The server supplies the time, random seed
and source of random bytes. This minimal in-memory server waits for
a shutdown signal.

```rust
use tasks::drivers::{FileProvider, mail, timing};
use transport_http::{Settings, serve};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let provider = FileProvider::temporary(None)?;
    let settings = Settings {
        drivers: vec![timing(), mail(provider)],
        on_listening: Box::new(|addr, _| println!("Tasks listening on {addr}")),
        ..Settings::default()
    };
    serve(tasks::start, tasks::http(), settings, std::future::pending())?;
    Ok(())
}
```

With the default settings it prints this line on startup.

```text
Tasks listening on 127.0.0.1:8080
```

The [`tasks-serve` binary](../src/bin/serve.rs) uses
`tasks::start_with_journal` to pass a fourth argument, the optional
journal. With a store, it also points the file provider at the mail
directory.

Use this map to find the source of a rule and the tests that exercise it.

| To change | Start here | Check |
| --- | --- | --- |
| Task fields or stages | [Tasking.concept](../app/concepts/Tasking.concept) and [Rust actions and queries](../src/tasking/mod.rs) | [Generated calls](../tests/generated_runtime.rs) |
| Sharing user and task IDs | [Tasks.app](../app/Tasks.app) | [Composition checks](../tests/compositions.rs) |
| Access to tags, bookmarks or flags | [Organizing requests](../app/compositions/organizing.composition) | [Replay script](../tests/file_server/replay/script.rs) |
| Public routes and cookie handling | [HTTP contract](../src/lib.rs) and [server](../src/bin/serve.rs) | [Client](../tests/client.rs) and [private requests](../tests/file_server/drivers/exposure.rs) |
| Reminders and message text | [Reactions](../app/compositions/reminders.composition) and [Rust computations](../src/computing.rs) | [Timer tests](../tests/file_server/drivers/timing.rs) and [replay script](../tests/file_server/replay/script.rs) |
| Delivery and retries | [Drivers](../src/drivers/mod.rs), [mail driver](../src/drivers/mail.rs) and [file provider](../src/drivers/file.rs) | [Mail tests](../tests/file_server/drivers/mail.rs) |

After changing the request definitions, [refresh the expected files](../README.md#refresh-the-expected-files).
