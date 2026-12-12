# persistence

A sync-engine app keeps its data in memory. A *file journal* records
changes in a local directory so the app can recover its data on restart.
The `persistence` crate supplies the journal and a command for inspecting
the files without running the app.

The crate requires Unix. The *writer* is the part of the app that
appends changes through a writable journal. Opening that journal
takes an exclusive lock on the directory's `LOCK` file. While the
writer holds it, a second writable open returns `JournalError::Locked`.
Crash recovery requires a local file system and device that honor
requests to sync data to disk.

## An ordered list

The example app keeps items in a *seq*, an ordered collection. It also
has a flag. The flag is an optional *singleton*, so the app can have
at most one. It has no fields. Only its presence matters.

Between runs the app changes its *schema*, the declarations that
describe the stored data. It adds another optional singleton, a note
with an optional text field.

A *request* asks the app to do work, such as adding an item. The
[engine](../engine/README.md) groups work it can keep or roll back
together in a *flow*. Startup runs a flow too. Each time a flow saves
changes, the journal records one *commit*. Its *sequence number* gives
its place in the journal, starting at 1.

The table shows all three commits in the [example directory](tests/fixtures/transition/).
The journal uses `startup` as the request name for both startup flows.
The first creates the store. The second saves the new schema.

| Sequence | Request | Items in order | Flag | Note |
| --- | --- | --- | --- | --- |
| 1 | `startup` | `first` | Absent | Undeclared |
| 2 | `startup` | `first` | Present | `text` is `added` |
| 3 | `add` | `second`, `first` | Present | `text` is `added` |

A [concept](../concept/README.md) defines one part of the app's data
and operations. The app names each instance of a concept. Here the
instance `Example` declares `Items`.

A *block* holds the data for one declaration. The engine forms an
item's identity from the block name (`Example.Items`), a `~` and the
next number from the block's identity counter. The first item keeps
the identity `Example.Items~1` even when it moves.

The journal records changes to a seq's order as *order edits*. The
format has no insert-before edit. At sequence 3 the app appends
`second` (`Example.Items~2`), then moves it before `Example.Items~1`.

## What survives a restart?

The example contains three journal files.

```text
log-1
snap-1
log-2
```

The journal writes one record per commit to a log. Each log file is
a *segment* named for its first sequence. The *creation record* in
`log-1` includes the first startup. Records 2 and 3 share `log-2`.

A *checkpoint* holds the complete state at one sequence. A *snapshot*
stores a checkpoint in a separate file, here `snap-1`. When the schema
changes, the writer puts a *transition checkpoint* in the first record
of a new segment, here record 2.

On restart the journal looks for a snapshot by file name. It reads
`snap-1` and restores the state at 1, so it can skip `log-1`. The
header of `log-2` gives the new schema. Comparing it with the schema
in `snap-1` tells the journal to require a transition checkpoint at 2.

Record 2 replaces the snapshot state. The engine then applies the
changes in record 3. Applying saved changes without running the app's
actions again is *replay*.

In the picture, blue marks the files startup reads. The arrow from the
snapshot to the next segment gives the read order. Each vertical line
connects a record or snapshot to the resulting Items, Flag and Note.
Its label says what startup does with that file. The Note at 1 is
undeclared because the schema has no note yet.

![Startup reads snap-1, skips log-1 and reads log-2. Record 2 replaces the snapshot state with first, the flag present and the note added. Record 3 puts second before first.](docs/images/recovery-path.svg)

To *publish* a file, the writer syncs a temporary file, renames it into
place and syncs the directory. The writer can publish two versions of
`log-2` at the same path.

1. Before publishing `snap-1`, the writer closes `log-1` by publishing
   `log-2` with just the old schema's header.
2. When the schema changes at the next startup, the writer replaces
   `log-2`. It publishes the new header and record 2 together.

When the journal finds `snap-1`, it checks for `log-2` by name.
A file with only the new header passes that check. The new schema
requires record 2, so the journal rejects the file when it reaches
the end just after the header.

## Check an incomplete copy

Use Rust 1.100 on Unix. Start in the workspace root. These commands
copy two of the example files into a temporary directory and leave
`log-2` behind.

```sh
root=$PWD
fixture="$root/crates/persistence/tests/fixtures/transition"
copy=$(mktemp -d)
cp "$fixture/log-1" "$fixture/snap-1" "$copy/"
cd "$copy"
```

The read-only `verify` command checks how far recovery can get. Use
`--expect 3` to require at least the three commits in the example.

```sh
cargo run -q --manifest-path "$root/Cargo.toml" -p persistence -- verify . --expect 3
```

The command exits with status 1 and names the missing segment on
standard error.

```text
./log-2 at byte 0, sequence 2: missing log segment after snapshot
```

Complete the copy from the same example directory and repeat the check.

```sh
cp "$fixture/log-2" .
cargo run -q --manifest-path "$root/Cargo.toml" -p persistence -- verify . --expect 3
```

On the complete copy, `verify` decodes all three records. It prints
record 1's order edit without applying it because `snap-1` already
supplies the state at 1. Record 2 replaces that state and replay
applies both edits in record 3.

`verify` prints the last recoverable sequence and one line per record
with order edits or a transition checkpoint. It groups each
record's `edits` by `block` under `orderEdits`. In the checkpoint,
`counter` gives the last number allocated and `order` lists the items
by identity. The flag is present with `"value":null` because it has no
fields.

```text
Recoverable through sequence 3
{"sequence":1,"orderEdits":[{"block":"Example.Items","edits":[{"id":"Example.Items~1","append":true}]}]}
{"sequence":2,"checkpoint":[{"block":"Example.Items","counter":1},{"block":"Example.Items","id":"Example.Items~1","value":{"name":"first"}},{"block":"Example.Items","order":["Example.Items~1"]},{"block":"Example.Flag","singleton":true,"value":null},{"block":"Example.Note","singleton":true,"value":{"text":"added"}}]}
{"sequence":3,"orderEdits":[{"block":"Example.Items","edits":[{"id":"Example.Items~2","append":true},{"id":"Example.Items~2","before":"Example.Items~1"}]}]}
```

Return to the workspace root with `cd "$root"`. You can now remove the
temporary copy.

A backup can end at a complete record with no sign of later commits.
Pause writes before copying. Sync the journal. At copy time, record
the *durable sequence* (the last sequence covered by the sync) outside
the backup. Pass that number to `--expect` when checking the copy.
Keep backups private because they contain the app's data.

## Use the journal in an app

The engine defines `Journal`, the interface for saving and loading
commits. `persistence::open` returns a file journal. Choose
`OpenMode::Existing` for a restart or `OpenMode::CreateIfMissing` to
allow creation. The parent directory must exist.

To try a [generated Rust app](../codegen/README.md), start
[Tasks](../../example-apps/tasks/src/lib.rs) with a fresh directory.
Its `start_with_journal` function puts the
journal in the startup options (`StartOptions`) it passes to `App::start`.
Startup loads the store and checks the app's rules, such as unique keys.

From the workspace root, create a temporary binary crate. Building
Tasks requires a C compiler.

```sh
demo=$(mktemp -d)
cargo new -q --vcs none "$demo/start-app"
cat >> "$demo/start-app/Cargo.toml" <<EOF
engine = { path = "$PWD/crates/engine" }
persistence = { path = "$PWD/crates/persistence" }
tasks = { path = "$PWD/example-apps/tasks" }
EOF
```

Replace `$demo/start-app/src/main.rs` with this program. It uses a fixed
time and seed for startup. The callback reports secure randomness as
unavailable because this example runs no requests that need it.

```rust
use persistence::{OpenMode, open};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::args_os().nth(1).ok_or("missing directory")?;
    let journal = open(directory, OpenMode::CreateIfMissing)?;
    let app = tasks::start_with_journal(
        1,
        0,
        |_| Err(engine::EntropyUnavailable),
        Some(journal),
    )?;
    app.checkpoint()?;
    println!("Checkpoint complete");
    Ok(())
}
```

Start Tasks and take a snapshot in a new store.

```sh
cargo run -q --manifest-path "$demo/start-app/Cargo.toml" -- "$demo/store"
```

The journal prints the new store's absolute path on standard error.
The temporary directory varies. Here `…` stands for its parent.

```text
created a new store at …/tmp.eZ5IzRgR8H/store
```

The program prints this line on standard output.

```text
Checkpoint complete
```

Direct app calls sync writes before returning by default. The
[HTTP server](../transport-http/README.md) can sync several commits
together. A read can see a change before the sync finishes, so the
server [waits to send the reply](docs/how-it-recovers.md#when-can-the-app-answer).

Call `app.checkpoint()` between flows. For grouped writes, import
`engine::Served` and call `app.sync()?` first. With `open`, the app
takes the snapshot from live state. With `open_with_snapshots`, a
background thread can rebuild the state from journal files and save
the snapshot. When the writer [queues that work](docs/reference.md#snapshot-scheduling),
`app.checkpoint()` returns without waiting for the snapshot.

## Further reading

[How recovery works](docs/how-it-recovers.md) follows the list through
a crash, a snapshot and a schema change. The
[API and command reference](docs/reference.md) covers opening a journal,
requesting checkpoints and inspecting a store with `log`, `dump` and
`verify`. [Format version 6](FORMAT.md) specifies the bytes on disk.

## Development

Put Bun on `PATH` for the [independent format reader](tests/read-format.mjs).
These commands run from the workspace root.

| Command | What to check |
| --- | --- |
| `cargo test -p persistence` | The [journal tests](src/tests.rs) and [integration tests](tests/) pass, including the comparison with the Bun reader. |
| `cargo doc -p persistence --no-deps` | Cargo generates `doc/persistence/index.html` in the target directory. |
| `cargo test -p tasks --test file_server replay::` | The [Tasks replay tests](../../example-apps/tasks/tests/file_server/replay.rs) compare replies and recovered state across runs. |
