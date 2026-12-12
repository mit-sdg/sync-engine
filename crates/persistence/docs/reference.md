# `persistence` API and command reference

Use the [file journal](../src/lib.rs) for a writable app, `read_state`
for read-only replay in Rust and the [inspection commands](#inspection-commands)
for a directory or backup. The crate requires Unix. The
[format specification](../FORMAT.md) defines the file names and encodings.

## The example store

The [ordered list](../README.md#an-ordered-list) introduces the app's
flows and stored data. Use this table to locate each [checkpoint](../README.md#what-survives-a-restart)
and commit in the [example directory](../tests/fixtures/transition/).

| File | Sequence | Contents |
| --- | --- | --- |
| `log-1` | 1 | Creation record. Item `Example.Items~1` has name `first`. The flag is absent. |
| `snap-1` | 1 | Snapshot of the same state. |
| `log-2` | 2 | New schema and transition checkpoint. The flag is present and the new note has text `added`. |
| `log-2` | 3 | Append `Example.Items~2` with name `second` and move it before `Example.Items~1`. |

## `open` and `open_with_snapshots`

Both functions return a boxed `Journal`, the [engine's interface](../../engine/src/persistence.rs)
for saving and loading commits. Use `OpenMode` to choose whether the
journal can create a store. A failed open returns a [`JournalError`](#errors).

With `open`, `app.checkpoint()` takes a snapshot of the live store.
With `open_with_snapshots`, a background thread (the *checkpointer*)
replays the journal through the requested sequence. It calls your
`rebuild` function with a separate copy of the state from replay
([`LoadedState`](#loadedstate)). The writer can keep changing the live store.

Check the replayed data and return the complete state as a `Snapshot`
or report a `LoadError`. The [Tasks callback](../../../example-apps/tasks/src/lib.rs)
uses `Store::snapshot_from_loaded` to decode rows and check rules such
as unique keys in a separate store. The [handoff example](#reproduce-the-snapshot-handoff)
shows a callback that copies stored values. Use `segment_bytes` to set
the [size threshold for automatic snapshots](#automatic-builds-and-shutdown).

```rust
pub fn open(
    directory: impl AsRef<Path>,
    mode: OpenMode,
) -> Result<Box<dyn Journal + Send>, JournalError>

pub fn open_with_snapshots(
    directory: impl AsRef<Path>,
    mode: OpenMode,
    segment_bytes: u64,
    rebuild: impl Fn(LoadedState) -> Result<Snapshot, LoadError> + Send + 'static,
) -> Result<Box<dyn Journal + Send>, JournalError>
```

The writer resolves the directory, opens or creates `LOCK` and tries
to lock it exclusively without waiting. It syncs the parent directory,
if any, and the directory itself. Dropping the journal releases the lock.

Opening does not replay records. At startup the engine calls
[`Journal::load_state`](#read_state-and-journalload_state) once, or
uses [the migration interface](#journalmigration) if the app supplies
migration steps. A load failure returns a `LoadError`.

`OpenMode` determines how each operation handles an absent store.

| Mode | Directory missing at open | No journal files at `load_state()` |
| --- | --- | --- |
| `OpenMode::Existing` | `JournalError::MissingStore` | `LoadError::Journal(JournalError::MissingStore { … })` |
| `OpenMode::CreateIfMissing` | Create the directory. Its parent must exist. | Allocate a random 16-byte store identity and return `Ok(None)`. |

Pass the journal to the generated `App::start` in
`StartOptions { journal: Some(journal), ..Default::default() }`.
For a new store, the first sync publishes `log-1` with the creation
record. See [Tasks startup](../README.md#use-the-journal-in-an-app) for an app
that also supplies migration steps.

## `read_state` and `Journal::load_state`

Both calls replay the journal under its stored schema. They return
stored values before the app decodes them into Rust types or checks
rules such as unique keys.

```rust
pub fn read_state(directory: impl AsRef<Path>) -> Result<LoadedState, LoadError>

fn load_state(&mut self) -> Result<Option<LoadedState>, LoadError>
```

- `read_state` tries a shared lock for the duration of the call if
  `LOCK` exists. It creates and repairs nothing. An empty directory gives
  `MissingStore`. A missing directory gives an I/O error while listing it.
  An exclusive lock gives `Locked`.
- `load_state` uses the writer's lock. It returns `Some` for an existing
  store. It finishes [writable recovery](how-it-recovers.md#what-if-a-crash-interrupts-an-append)
  before returning. This can truncate a damaged log suffix even if a
  later app check fails. A second load returns `Unavailable`.

After damage to the log, either call can return the recoverable prefix.
During writable recovery the library writes warnings about skipped
snapshots and log truncation to standard error. `read_state` prints
no warnings. Neither call returns warnings to the caller. Compare
the recovered sequence with an independent record of how far the
store should reach.

After a successful writable load, `Journal::store_id()` returns the 16-byte
identity from the file headers or the identity allocated for a new
store. Use it to tell stores apart even when their sequence numbers
match.

### `LoadedState`

`LoadedState.state` is a `StoredState`. It holds the stored declarations
in `schema` and a map of declaration names to `BlockState` values in
`blocks`.

These public fields locate the replay result in the log.
The last column gives their values after reading the example directory.

| Field | Meaning | Example |
| --- | --- | --- |
| `last_sequence` | Last recovered commit number | `3` |
| `last_trace` | [Journal trace number](how-it-recovers.md#what-goes-into-the-journal) of that commit | `TraceId(2)` |
| `committed_now` | Maximum committed time across the snapshot and records read, in milliseconds since the Unix epoch | `3` |
| `source` | Location of the latest checkpoint used, or the first log header if there is no checkpoint. | Transition checkpoint in `log-2`, byte 581, sequence 2 |

### `BlockState`

A row stores the fields of one member. The engine represents each
row as a [wire value](../../engine/src/wire.rs), a Rust `Value` that
can hold an object, a list or a scalar. Use the following fields to
distinguish row contents, identity allocation and order.

| Field | When set | Example |
| --- | --- | --- |
| `counter` | `Some(last)` for a block that allocates identities. The counter includes removed members. | `Some(2)` for `Example.Items` |
| `rows` | Map from identity strings to current row values. Empty for singletons. | `Example.Items~1` maps to the row with name `first`. |
| `order` | `Some` for a seq, including an empty seq. Read identities in this order to visit the rows. | `Example.Items~2`, then `Example.Items~1` |
| `singleton` | `None` for other blocks. `Some(None)` for an absent singleton. `Some(Some(value))` for a present singleton. | `Example.Flag` changes from `Some(None)` to `Some(Some(Value::Null))` at 2. |

### Read the items in order

Use Rust 1.100 on Unix. Run the commands from the workspace root
in the same shell. The program uses a path relative to that root.
Create a temporary crate outside the workspace and give it a path
dependency on `persistence`.

```sh
demo=$(mktemp -d)
cargo new -q --vcs none "$demo/inspect-items"
cat >> "$demo/inspect-items/Cargo.toml" <<EOF
persistence = { path = "$PWD/crates/persistence" }
EOF
```

Replace `$demo/inspect-items/src/main.rs` with this program. It follows
`order` to look up each row by identity.

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let loaded =
        persistence::read_state("crates/persistence/tests/fixtures/transition")?;
    if let Some(source) = loaded.source {
        println!("Base at {source}");
    }
    println!("Recovered through sequence {}", loaded.last_sequence);
    let items = loaded.state.blocks.get("Example.Items").ok_or("no items")?;
    for id in items.order.as_ref().ok_or("no order")? {
        let row = items.rows.get(id).ok_or("missing row")?;
        println!("{id} {row:?}");
    }
    Ok(())
}
```

Run the program using its own manifest.

```sh
cargo run -q --manifest-path "$demo/inspect-items/Cargo.toml"
```

The first line identifies the transition checkpoint that replaces the
state from `snap-1`. The [read order](how-it-recovers.md#where-does-replay-start)
explains why the journal opens both files.

```text
Base at crates/persistence/tests/fixtures/transition/log-2 at byte 581, sequence 2
Recovered through sequence 3
Example.Items~2 Object([("name", String("second"))])
Example.Items~1 Object([("name", String("first"))])
```

## `Journal::append` and `Journal::sync`

The engine calls these methods for generated apps. A direct caller
must call `load_state()` first.

A `SchemaDescription` defines the stored declarations. A `ChangeSet`
holds the request name, time, trace identifier and changes for one
commit. A `Snapshot` supplies the full state when the schema changes.

```rust
fn append(
    &mut self,
    sequence: u64,
    schema: &SchemaDescription,
    commit: &ChangeSet,
    checkpoint: Option<&Snapshot>,
) -> Result<(), JournalError>

fn sync(&mut self) -> Result<u64, JournalError>
```

Supply the next consecutive sequence with `sequence < u64::MAX`.
A successful append advances the committed sequence. A successful sync
makes all appended records durable and returns the durable sequence,
or 0 for an empty store.

For creation and schema changes, the writer prepares a new segment
under a temporary name. Sync [publishes](../FORMAT.md#publication-and-recovery)
that segment. Before changing the schema, sync all prior commits.
Pass the new schema and the complete state under that schema. The
transition checkpoint replaces the changes in the record and keeps
the commit's request name, time and trace.

The table shows which appends can share a sync.

| Append | Required input | Before the next append |
| --- | --- | --- |
| Creation | Sequence 1, initial schema, creation changes and `None` | Sync to publish the first segment. |
| Same schema | Changes and `None` | More commits can share one sync. |
| Changed schema | New schema and `Some(checkpoint)` | Sync to publish the new segment and apply retention. |

`JournalError::Encoding` during append leaves the journal writable and
the sequence available. Stop writing on any other append error or a
failed sync. Publication can fail after the rename, so the commit
may survive.

1. Drop the journal to release the lock.
2. Reopen the directory with `OpenMode::Existing`. If the directory
   is missing, `open` returns `JournalError::MissingStore`.
3. Call `load_state()`. If the first sync failed before the rename,
   the directory can exist without a published `log-1`. The call
   then returns `LoadError::Journal(JournalError::MissingStore { … })`.
4. On a successful load, compare `last_sequence` with the sequence
   you tried to write before deciding whether to retry.

## Snapshot scheduling

Request a checkpoint with `app.checkpoint()` between flows.
On failure the app returns an `engine::Fault`. Its `persistence_error()`
identifies `LoadError::CheckpointPendingCommit` before the first commit
under the current schema or `LoadError::CheckpointPendingSync` while
commits still need a sync. For grouped writes, use `sync()`
from [`engine::Served`](../../engine/src/serving.rs) first.

The app calls `Journal::request_checkpoint`. The `CheckpointRequest`
result selects who builds the snapshot. A live repair replaces damaged
history with a snapshot of the app's durable state.

| Result | When | App behavior |
| --- | --- | --- |
| `Snapshot` | `open`, or a live repair with `open_with_snapshots` | Collect live state and call `Journal::checkpoint(&snapshot)` synchronously. |
| `Queued` | Background build | Return without waiting for publication. A newer request can replace one that is still waiting. |

The journal can skip a snapshot write if a checkpoint already covers
the requested sequence. This includes a transition checkpoint.

### Automatic builds and shutdown

With `open`, the journal has no background thread.
`Journal::log_growth()` returns `Some(LogGrowth { bytes, since })`
for nonempty growth since the last checkpoint and `None` otherwise.
It counts the bytes of ordinary commit frames, including prefixes.
It excludes segment headers and transition checkpoints. `since` is
the earliest time on those commits in milliseconds since the Unix epoch.

With `open_with_snapshots`, `log_growth()` returns `None`. The writer
tracks the same measurements for the active segment, the file open for
appends. When all commits are durable, the HTTP server's writer calls
`maintain_journal(now)` on the app. The app calls `Journal::maintain`
to check the checkpointer's result and the active segment's growth.

These limits apply when the active segment contains at least one
ordinary commit.

| Limit | Test |
| --- | --- |
| Size | Ordinary commit frames occupy at least `segment_bytes` bytes. Zero makes any growth sufficient. |
| Age | `now` is at least 86,400,000 milliseconds past the earliest ordinary commit time in the segment. |

At either limit the writer closes the segment and opens a new one.
The writer checks at maintenance calls, so a segment can exceed a
limit. It can also submit a closed segment left without a checkpoint.
[Tasks](../../../example-apps/tasks/src/bin/serve.rs) defaults to
64,000,000 bytes and rejects zero.

Sync before shutdown. Call `finish_journal()` while the app still owns
the live state. It calls `Journal::finish`, which waits for the
checkpointer and returns any repair request or fatal error. Dropping the journal
without finishing can discard pending builds.

### Background snapshot failures

Both `Journal::maintain` and `Journal::finish` return
`Result<JournalMaintenance, LoadError>`. On success, the
`JournalMaintenance` variant tells the engine what to do.

- `Ok(JournalMaintenance::Continue)` requires no action. A build
  can still be running when `maintain` returns.
- `Ok(JournalMaintenance::RepairSnapshot)` asks the engine to call
  `app.checkpoint()` to replace damaged history from live durable state.
  Successful repair removes the older checkpoints and logs. Failed
  repair stops the app.

On `Err(error)`, the engine stops the app. The table separates the
result the caller sees from the diagnostics the checkpointer writes
to standard error.

| Failure | Result | What the checkpointer does |
| --- | --- | --- |
| I/O or corruption error scanning closed files, or replay ends short | `Ok(JournalMaintenance::RepairSnapshot)` | Reports the replay failure and requests repair. |
| Replay metadata disagrees with the target, state checks fail or `rebuild` returns an error | `Err(error)` | Sends the `LoadError` to the writer. |
| Snapshot encoding fails | `Ok(JournalMaintenance::Continue)` | Reports the last checkpoint sequence and a lower bound on retained log bytes. Suspends automatic builds until an explicit request. |
| Snapshot write or publication fails | `Ok(JournalMaintenance::Continue)` | Reports the failure and keeps the log. A later rollover can try again. |
| Removing old files fails after publication | `Ok(JournalMaintenance::Continue)` | Reports the retention error. The new snapshot remains published. |

### Reproduce the snapshot handoff

Use Rust 1.100 on Unix for the
[background snapshot](how-it-recovers.md#how-can-a-snapshot-run-while-the-list-changes)
example. From the workspace root, create a temporary
crate and a writable copy of the example. Keep the same shell.

```sh
demo=$(mktemp -d)
cargo new -q --vcs none "$demo/handoff"
cat >> "$demo/handoff/Cargo.toml" <<EOF
engine = { path = "$PWD/crates/engine" }
persistence = { path = "$PWD/crates/persistence" }
EOF
cp -R crates/persistence/tests/fixtures/transition "$demo/store"
```

Replace `$demo/handoff/src/main.rs` with this program. The callback
pauses at sequence 3 while the writer clears and sets the flag. It
copies the example's stored values into a snapshot. For an app with
typed data, use the app's rebuild function to check its promises.

```rust
use engine::{
    TraceId,
    persistence::{Change, ChangeSet, JournalMaintenance, Snapshot},
    wire::Value,
};
use persistence::{OpenMode, open_with_snapshots};
use std::{sync::mpsc, time::Duration};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args_os().nth(1).ok_or("missing directory")?;
    let (ready, started) = mpsc::channel();
    let (resume, wait) = mpsc::channel();
    let mut journal =
        open_with_snapshots(&dir, OpenMode::Existing, 4096, move |mut loaded| {
            let _ = ready.send(());
            let _ = wait.recv_timeout(Duration::from_secs(10));
            let mut state = Vec::new();
            for declaration in loaded.state.schema.blocks {
                let block = declaration.name;
                let Some(data) = loaded.state.blocks.remove(&block) else {
                    continue;
                };
                if let Some(last) = data.counter {
                    state.push(Change::Counter {
                        block: block.clone(),
                        last,
                    });
                }
                for (id, row) in data.rows {
                    state.push(Change::Row {
                        block: block.clone(),
                        id,
                        value: Some(row),
                    });
                }
                if let Some(members) = data.order {
                    state.push(Change::Order {
                        block: block.clone(),
                        members,
                    });
                }
                if let Some(value) = data.singleton {
                    state.push(Change::Singleton { block, value });
                }
            }
            Ok(Snapshot { state })
        })?;
    let schema = journal.load_state()?.ok_or("empty store")?.state.schema;
    journal.request_checkpoint()?;
    started.recv_timeout(Duration::from_secs(10))?;
    for (n, request, value) in
        [(4, "clearFlag", None), (5, "setFlag", Some(Value::Null))]
    {
        let commit = ChangeSet {
            request: request.into(),
            now: n,
            trace: TraceId(n - 1),
            changes: vec![Change::Singleton {
                block: "Example.Flag".into(),
                value,
            }],
        };
        journal.append(n, &schema, &commit, None)?;
    }
    journal.sync()?;
    journal.maintain(5)?;
    resume.send(())?;
    if let JournalMaintenance::RepairSnapshot = journal.finish()? {
        return Err("snapshot needs repair".into());
    }
    Ok(())
}
```

Run the program and list the numbered files.

```sh
cargo run -q --manifest-path "$demo/handoff/Cargo.toml" -- "$demo/store"
(cd "$demo/store" && ls -1 log-* snap-*)
```

The journal writes these lines to standard error. The temporary
directory and timings vary. Here `…` stands for the parent of the
temporary directory. The lag is two sequences because the writer
synced through 5 while the checkpointer built `snap-3`.

```text
loaded the store at …/tmp.c9NyAArbYS/store through sequence 3
snapshot saved at sequence 3, build 28.022 ms, rollover 13.822 ms, lag 2 sequences
```

Only `ls` writes to standard output. It lists the three numbered files
after retention. Records 4 and 5 are in `log-4`.

```text
log-2
log-4
snap-3
```

## `Journal::migration`

A declared migration transforms stored data to fit a new schema.
For apps that register migration steps, the file journal returns
a [`MigrationJournal`](../../engine/src/persistence.rs). This interface
defers repairs until the engine validates the upgrade.

1. `load_for_migration()` returns the same kind of result as
   `load_state()` and leaves repairs pending for an existing store.
2. After validation, `finish_load()` truncates any recoverable damaged
   suffix and syncs the files needed for recovery.
3. For a declared migration, `append_migration(sequence, schema, commit,
   checkpoint)` saves the source journal in `before-migration-N` and
   stages a transition checkpoint at N+1. N is the last durable source sequence.
   To reuse an existing copy, the journal checks its store identity,
   sequence and schema.
4. `sync()` publishes the migration before startup.

An additive change preserves the meaning of the stored data. Without
a migration, the engine uses `append` with a transition checkpoint during
startup and skips the backup.

## Errors

[JournalError](../../engine/src/persistence/error.rs) describes file
journal failures. Loading wraps these in `LoadError::Journal`.
`LoadError::At` associates a replay or app error with a
`JournalLocation` containing a file, byte offset and sequence.

The table lists the errors the file journal can return. The enum also
includes `MigrationUnsupported` for implementations that lack migration
support.

| `JournalError` | Cause |
| --- | --- |
| `MissingStore` | The requested store does not exist. |
| `Locked` | Another holder prevents the requested lock. |
| `Io` | An operation failed. The error names the path, operation and detail. |
| `Corrupt` | A file name, frame, decoded record or segment boundary fails a format check. |
| `OtherStore` | Headers in the scan identify different stores. |
| `Encoding` | A value or length exceeds the encoding rules, or the sequence has no successor. |
| `Unavailable` | The journal cannot perform the operation in its current state, or the checkpointer stopped unexpectedly. |

Replay can return `LoadError::State` for inconsistent data, such as an
identity above its counter. App startup can also report incompatible
declarations (`Schema`), a failed migration (`Migration`), exhausted
trace numbers (`TraceExhausted`) or broken promises (`Promises`).

## Inspection commands

Use Rust 1.100 on Unix. From the workspace root, run
`cargo run -q -p persistence --` followed by a subcommand. Cargo
builds and runs the `persistence` binary. No installation is necessary.

The binary reads files without taking `LOCK`. It never truncates or
creates journal files. Use a stopped store or a copy. Concurrent writes
and retention can change the files during a scan.

These are the command forms. Both flags take unsigned 64-bit sequence
numbers.

```text
persistence dump <directory> [--until <sequence>]
persistence log <directory>
persistence verify <directory> [--expect <sequence>]
```

The command writes results to standard output and errors and warnings
to standard error. Exit status 0 can include warnings for a damaged
snapshot or log suffix. Errors, including failure to reach `--expect N`, give
status 1.

### `verify`

`verify` decodes retained records through the last recoverable sequence.
It restores the newest usable snapshot and applies only later changes.
Without a usable snapshot it [starts with the retained log](how-it-recovers.md#what-if-the-snapshot-is-damaged).

In the example, `verify` compares the schema in `log-1` and the
[trace number](how-it-recovers.md#what-goes-into-the-journal) in record 1
with `snap-1`. It prints record 1's order edit without
applying it. Record 2 replaces the snapshot state. Replay applies
both edits in record 3.

`verify` checks counters, required singletons and seq orders in the
recovered state. At startup the app checks typed values and promises
such as unique keys.

`--expect N` requires a last sequence of at least N. A later
checkpoint can satisfy the check after retention removes record N.

On success, `verify` prints the last recoverable sequence and one JSON
line per retained record with order edits or a transition checkpoint.
See [the incomplete and complete copies](../README.md#check-an-incomplete-copy)
for both outcomes.

### `dump`

`dump` prints one JSON object with `sequence` and `state`. It includes
`orderEdits` and `transitions` when the retained records through that
sequence contain them. The default is the last recoverable sequence.
`--until N` selects exactly N. A sequence before retained history or
after the recoverable end gives an error.

From the workspace root, inspect the store before the note exists.

```sh
cargo run -q -p persistence -- dump crates/persistence/tests/fixtures/transition --until 1
```

In the `state` object, `singleton` reports presence. The flag is absent
at sequence 1, so `dump` shows `"singleton":false`.

In a [change or checkpoint entry](../FORMAT.md#changes-and-row-layouts),
`"singleton":true` identifies the target. The entry in `snap-1` omits
`value` because the flag is absent. A present flag needs a `value`,
which is `null` because the flag has no fields.

The schema at 1 has no `Example.Note`. The outer `orderEdits` lists
records by sequence. Inside each record, `orderEdits` groups the
edits by block.

```json
{"sequence":1,"state":{"Example.Items":{"counter":1,"rows":{"Example.Items~1":{"name":"first"}},"order":["Example.Items~1"]},"Example.Flag":{"singleton":false}},"orderEdits":[{"sequence":1,"orderEdits":[{"block":"Example.Items","edits":[{"id":"Example.Items~1","append":true}]}]}]}
```

Inspect the same store after the schema change.

```sh
cargo run -q -p persistence -- dump crates/persistence/tests/fixtures/transition --until 2
```

The fieldless flag is present (`"singleton":true,"value":null`).
The new note appears in both the state and the transition checkpoint.

```json
{"sequence":2,"state":{"Example.Items":{"counter":1,"rows":{"Example.Items~1":{"name":"first"}},"order":["Example.Items~1"]},"Example.Flag":{"singleton":true,"value":null},"Example.Note":{"singleton":true,"value":{"text":"added"}}},"orderEdits":[{"sequence":1,"orderEdits":[{"block":"Example.Items","edits":[{"id":"Example.Items~1","append":true}]}]}],"transitions":[{"sequence":2,"checkpoint":[{"block":"Example.Items","counter":1},{"block":"Example.Items","id":"Example.Items~1","value":{"name":"first"}},{"block":"Example.Items","order":["Example.Items~1"]},{"block":"Example.Flag","singleton":true,"value":null},{"block":"Example.Note","singleton":true,"value":{"text":"added"}}]}]}
```

### `log`

`log` prints one JSON object per retained commit. Each object contains
`sequence`, `request`, `time` and `trace`. The command includes
`orderEdits` or `checkpoint` where applicable. It decodes the records
without applying the changes. Use `verify` to check replay.

From the workspace root, list the records in the example directory.

```sh
cargo run -q -p persistence -- log crates/persistence/tests/fixtures/transition
```

The output includes the creation record because the example retains
`log-1` alongside `snap-1`.

```jsonl
{"sequence":1,"request":"startup","time":1,"trace":0,"orderEdits":[{"block":"Example.Items","edits":[{"id":"Example.Items~1","append":true}]}]}
{"sequence":2,"request":"startup","time":2,"trace":1,"checkpoint":[{"block":"Example.Items","counter":1},{"block":"Example.Items","id":"Example.Items~1","value":{"name":"first"}},{"block":"Example.Items","order":["Example.Items~1"]},{"block":"Example.Flag","singleton":true,"value":null},{"block":"Example.Note","singleton":true,"value":{"text":"added"}}]}
{"sequence":3,"request":"add","time":3,"trace":2,"orderEdits":[{"block":"Example.Items","edits":[{"id":"Example.Items~2","append":true},{"id":"Example.Items~2","before":"Example.Items~1"}]}]}
```
