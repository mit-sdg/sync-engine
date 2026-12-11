# Task: the engine's own example app carries its end-to-end tests

The forum (`example-apps/forum`) is moving to the commons repository. Today
it also hosts the engine's end-to-end tests (crash kills, parallel reads,
paused sync, request keys, scale, drivers, persistence), so the engine needs
an example app of its own to carry them. It's small, built from the concepts
in `notes/ssf/examples.md`, and shows the engine on its own terms.

## The app: `example-apps/tasks`, a small team task board

**Concepts** (`app/concepts/`):
- **Copied from `notes/ssf/examples.md`:** Authenticating, Sessioning,
  Tasking, Tagging, Bookmarking, and Flagging, changed only where the app needs
  it.
  - Tasking gains `moveBefore(Task, before: Task)` and a paged
    `getTasks(limit: optional Count, after: optional Task)`.
- **New:** a small Profiling `[User]` with `an optional Email`.
- **Copied from the forum,** reduced to what this app uses: Timing `[Subject]`
  and Mailing.

**Bindings** (`app/Tasks.app`):
- Tasking's Assignee, Bookmarking's and Flagging's User, and Profiling's User
  are Authenticating's users.
- Tagging's Target, Bookmarking's Item, Flagging's Target, and Timing's Subject
  are Tasking's tasks.

**Requests:**
- **Accounts:** register, login, logout, me, and set email.
- **Tasks:**
  - add a task (title, dueAt), which also schedules a reminder at dueAt;
  - assign, finish, cancel, move before another, get one;
  - list with `limit` and `after`.
- **Tags:** create a tag, tag a task, untag, a task's tags, the tasks with a
  tag.
- **Bookmarks:** save, unsave, a user's saved tasks.
- **Flags:** flag a task, uphold, dismiss, the open targets.
- **The drivers' requests,** as the forum has them: pending timers, delivery,
  and mail claim and report.

**Reactions:**
- Finishing or canceling a task cancels its reminder.
- A delivered reminder mails the assignee, if the task is still open and the
  assignee has an email.

**Also:** a schema history in `schema/` with at least one declared migration
step, the generated `Tasks.flow` and `client.ts`, and a README that presents
it as the engine's example app.

## The tests

Bring over every engine-focused test the forum hosts, rewritten against this
app with the same checks:

- `file_server/`:
  - `crash.rs` and `crash_server.rs`: 5 kills by default, with the 30- and
    300-kill runs `#[ignore]`d, using the replay oracle;
  - `parallel.rs`, `paused_sync.rs`, `request_keys.rs`, `sessions.rs`;
  - `scale.rs`: ignored, release mode;
  - the `drivers/` tests: mail, timing, checkpoints, exposure;
- `persistence_codec.rs`, `persistence_schema.rs`, `serve.rs`,
  `generated_runtime.rs`, `client.rs`;
- an end-to-end test that the declared migration upgrades a stored journal
  (with a fixture store), and a replay of a scripted workload in process,
  through restart, through background snapshots, and over HTTP, compared with
  the oracle, like the forum's `wire_replay` but with this app's own script.

Check what `crates/persistence/tests/` and `crates/codegen-tests` already
cover, so nothing is duplicated. Report a table mapping each forum test to
its replacement, or to the crate test that already covers it.

## Rules and done means

- **Follow:** `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
  dependencies beyond what the forum already uses.
- **Don't touch:** `example-apps/forum` (it leaves in a later step) and
  `notes/`. Don't commit or push.
- **Speed:** `cargo test --workspace` stays fast. Report its time before and
  after; the tasks app's default tests should add well under 15 s.
- **Checks:** the default tests three runs in a row, the ignored ones once
  (release where marked), clippy with `-D warnings`, `fmt --check`, docs.
- **Report:** the app's concepts and requests, the test mapping, net lines,
  and the timings.
