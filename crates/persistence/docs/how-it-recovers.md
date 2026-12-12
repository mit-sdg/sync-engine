# How recovery works

In the [ordered list](../README.md#an-ordered-list), a crash during the
last write can leave the app with just `first`. Both edits in the
`add` flow share record 3, so [replay](../README.md#what-survives-a-restart)
applies both or neither.

## What goes into the journal?

A *row* holds the fields of one member of a collection. The engine
collects the changes from the flow in one *change set*. For `add` it
advances the identity counter to 2, writes the row for `second` and
records both order edits. Removing the item later leaves the counter
at 2 so the app cannot reuse the number.

The journal writes the change set in one record. Its `time` is the
flow's time in milliseconds since the Unix epoch. The engine assigns
each commit a journal trace number. Trace numbers start at 0 and
sequences at 1, so record 3 has trace 2.

This is the JSON in record 3. The [inspection commands](reference.md#inspection-commands)
group the changes that contain `edits` under `orderEdits`.

```json
{"request":"add","time":3,"trace":2,"changes":[{"block":"Example.Items","counter":2},{"block":"Example.Items","id":"Example.Items~2","value":{"name":"second"}},{"block":"Example.Items","edits":[{"id":"Example.Items~2","append":true},{"id":"Example.Items~2","before":"Example.Items~1"}]}]}
```

Identities alone cannot recover the order. Sorting by identity would
put `first` at the front. The engine applies the edits in order and
checks that the seq contains each row exactly once.

### What else can survive a restart?

In the *ClearFlag* variant, the app clears the flag after adding an
item. The `add` request calls an action to append `second`. When that
action succeeds, the engine queues `ClearFlag`, an
[`after` reaction](../../../notes/compositions/02-language.md#after-commit)
that runs in a separate flow. The queued invocation is a *pending run*.

Suppose the next action declines to move `second` before `first`.
The action returns a *refusal* named `OrderLocked`. The engine rolls
back the action's writes. Two ways of ending the request give the
client the same error code.

- Without a handler, the request fails with `OrderLocked`. The engine
  rolls back the append and the pending run. Only `first` remains.
- With `on OrderLocked: commit error OrderLocked`, the `add` flow
  commits the append and the pending run together if the commit
  checks pass. The list now reads `first`, then `second`.

An execution fault rolls back the whole flow in either case.

Suppose the journal has synced the `add` commit. On success the
`ClearFlag` flow clears the flag and removes the pending run in one
record. If a crash interrupts that write, the app recovers either
the pending run or the cleared flag with no pending run.

## When can the app answer?

The [HTTP server](../../transport-http/README.md) runs one writer thread
and a pool of reader threads. The writer can group several commits in
one sync. A reader handling a concurrent request can see `second`
while the writer is still syncing record 3.

The engine tracks two positions so the server can delay an answer
until its data can survive a crash.

- The *committed sequence* reaches 3 when the journal accepts record 3.
- The *durable sequence* reaches 3 when the sync succeeds.

Each reply has a *watermark*, the sequence the server must sync
through before sending it. In the original list, the writer takes
3 as the watermark for `add`. The reader takes a read lock, which
allows other readers and prevents writes to the app during the flow.
Just before running the flow, the reader copies the committed sequence
into its watermark.

The picture shows why both replies wait for the same sync. Where the
reader lane connects to the committed sequence, the reader takes 3
as its watermark. Dashed boxes show how long each reply waits.

![The writer appends record 3. A reader sees second, then first during the sync. The server releases both replies once the durable sequence reaches 3.](images/reply-wait.svg)

### What if the client gets no answer?

A failed sync stops the writer. If the server cannot tell whether a
waiting request's commit is durable, it closes the connection. If it
has no commit recorded for that request, it returns HTTP 500. If it
knows the commit is durable, it returns HTTP 500 with `"committed":true`.
[Group commit and parallel reads](../../../notes/engine/09-group-commit-and-parallel-reads.md)
describes the release rules.

The connection can also break after a successful sync. A missing
reply alone cannot tell the client whether the write survived.

## Where does replay start?

The journal looks for the newest usable snapshot by file name.
To find a transition checkpoint it has to read the log. Each file
starts with a header that identifies the store, format version and
schema.

At startup the journal reads the [example files](../tests/fixtures/transition/)
in this order.

1. The journal checks that `log-2` exists before it opens `snap-1`.
2. The journal reads the header and state in `snap-1`. The engine
   restores `first` with the flag absent and checks the seq order.
   The journal skips `log-1`.
3. The journal reads the header of `log-2`. Its schema adds
   `Example.Note` to the schema in `snap-1`. This difference requires
   a transition checkpoint.
4. At byte 581, record 2 replaces the state from `snap-1` with the
   complete state under the new schema. The flag is present and the
   note has text `added`.
5. The engine applies record 3 at byte 952. The list now contains
   `second`, then `first`.

The Rust function `read_state` follows the same steps as startup.
Its [result](reference.md#loadedstate) gives record 2 as `source`
because that checkpoint supplies the state to which the engine
applies record 3. The schema comes from the header of `log-2`.

The `verify` command reads `snap-1`, `log-1`, then `log-2`. It checks
the schema in the header of `log-1` and the trace in record 1 against
the snapshot. It displays record 1's order edits without applying
them again.

The engine checks counters, singleton presence and seq orders during
replay. At startup the app decodes rows into Rust values, rebuilds
indexes and checks its *promises*, rules such as unique keys. To
locate errors, the engine remembers the last record that wrote each
surviving row or singleton after the checkpoint. If the app cannot
decode the row for `Example.Items~2`, the error can name `log-2` at
byte 952, sequence 3.

### What if the snapshot is damaged?

A checksum lets the journal detect changes to the bytes in a record
or snapshot. If `snap-1` fails its checksum and no other snapshot is
available, the journal starts at the earliest retained segment.
It stops at a damaged required record even if a later checkpoint exists.

In a copy that still has `log-1`, damage to the creation record
stops the scan before record 2. In a copy made after the journal
removed `log-1`, the first segment is `log-2`. Its first record is a
transition checkpoint, so it supplies the complete state at 2.

To try the damage cases, use Rust 1.100 and Python 3 on Unix. Start
at the workspace root. Keep the same shell through the examples.
These commands change the last byte of a copy of `snap-1` and
hide the [normal output](../README.md#check-an-incomplete-copy).

```sh
root=$PWD
fixture="$root/crates/persistence/tests/fixtures/transition"
work=$(mktemp -d)
cd "$work"
cp -R "$fixture" damaged
python3 - <<'PYTHON'
with open("damaged/snap-1", "r+b") as f:
    f.seek(-1, 2)
    f.write(b"!")
PYTHON
cargo run -q --manifest-path "$root/Cargo.toml" -p persistence -- verify damaged --expect 3 >/dev/null
```

The command reaches sequence 3 and exits with status 0. It prints
this warning on standard error.

```text
Warning: damaged/snap-1 at byte 440, sequence 1: frame checksum mismatch; damaged snapshot
```

## What if a crash interrupts an append?

A crash can damage any part of the writes since the last successful
sync. The journal puts each record in a *frame* with a length, checksum
and two sequence numbers. The *synced-through sequence* gives the
durable sequence when the writer appended the record. In record 3
it is 2.

In the [temporary directory](#what-if-the-snapshot-is-damaged), make
another copy called `torn`. Keep only the first 1,258 of the 1,268
bytes in `log-2` to cut ten bytes from record 3.

```sh
cp -R "$fixture" torn
python3 - <<'PYTHON'
with open("torn/log-2", "r+b") as f:
    f.truncate(1258)
PYTHON
cargo run -q --manifest-path "$root/Cargo.toml" -p persistence -- verify torn --expect 3
```

The command reports the last recoverable sequence and exits with status 1.

```text
Warning: torn/log-2 at byte 952, sequence 3: incomplete frame payload; dropped sequences 3 through 3; damaged log suffix after the recoverable prefix
Expected sequence 3; last recoverable sequence is 2
```

Inspection leaves the files alone. On writable load the journal
truncates `log-2` at byte 952 and syncs it before allowing appends.
Both order edits disappear with the missing row.

### What if a later frame survives?

A crash can damage the middle of a batch of unsynced writes. A damaged
length cannot tell the journal where the next frame begins. The journal
searches one byte at a time for [later frames](../FORMAT.md#damaged-log-suffix)
with valid checksums.

Suppose the app makes one more commit to clear the flag. In this
copy of `log-2`, the frame for record 3 starts at byte 952 and fails
its checksum. The journal starts searching at byte 953 and finds
the intact frame for record 4 at byte 1268.

Replay cannot apply record 4 across the gap. The table shows how its
synced-through sequence determines whether writable recovery can cut
the file at byte 952.

| Record 4 synced through | What the journal knows | Result |
| --- | --- | --- |
| 2 | Both records could belong to one interrupted batch. | Keep records through 2. Drop 3 and 4 together on writable load. |
| 3 | A sync covered record 3 before the writer appended record 4. | Refuse to load the store. |

The picture aligns the two copies at byte 952. In each, the search
runs from byte 953 to record 4. Dashed outlines mark the records
writable recovery drops.

![Two copies of log-2 with a damaged record 3. When record 4 was synced through 2, recovery cuts at byte 952 and drops records 3 and 4 together. When record 4 was synced through 3, it shows that a sync covered record 3, so recovery refuses the store and cuts nothing.](images/damaged-segment.svg)

Any later frame can supply this evidence. The crash model assumes
that synced data stays intact. Without evidence of a later sync, damage
to the last synced batch can look like an interrupted write.

Only damage in the last segment qualifies for truncation. The journal
stops on damage to a log header, the creation record or any closed
segment. If the preceding segment or snapshot shows that the schema
changed, damage to the first record of the new segment also stops
replay. An invalid record with a valid checksum always stops replay.

To reproduce both rows, run this in the same temporary directory.
The script corrupts the end of record 3 in two fresh copies. It
constructs record 4 using the [frame layout](../FORMAT.md#files-and-frames)
and computes the checksum for each synced-through sequence.

```sh
python3 - "$fixture" <<'PY'
import shutil, struct, sys
from pathlib import Path
for synced in (2, 3):
    directory = Path(f"batch-{synced}")
    shutil.copytree(sys.argv[1], directory)
    data = bytearray((directory / "log-2").read_bytes())
    data[-1] ^= 1
    payload = b'{"request":"clearFlag","time":4,"trace":3,"changes":[{"block":"Example.Flag","singleton":true}]}'
    size = len(payload)
    crc = 0xffffffff
    for byte in struct.pack("<IQQ", size, 4, synced) + payload:
        crc ^= byte
        for _ in range(8):
            crc = (crc >> 1) ^ (0x82f63b78 if crc & 1 else 0)
    prefix = struct.pack("<IIQIQ", size, crc ^ 0xffffffff, 4, size ^ 0xffffffff, synced)
    (directory / "log-2").write_bytes(data + prefix + payload)
PY
for dir in batch-2 batch-3; do
    cargo run -q --manifest-path "$root/Cargo.toml" -p persistence -- verify "$dir" --expect 4
done
```

Both checks exit with status 1. Only the first reports a recoverable
prefix.

```text
Warning: batch-2/log-2 at byte 952, sequence 3: frame checksum mismatch; dropped sequences 3 through 4; damaged log suffix after the recoverable prefix
Expected sequence 4; last recoverable sequence is 2
batch-3/log-2 at byte 952, sequence 3: frame checksum mismatch
```

Return to the workspace root with `cd "$root"`. You can remove the
temporary copies in `$work`.

## How can a snapshot run while the list changes?

Copying live state would occupy the writer. With `open_with_snapshots`,
a background thread called the *checkpointer* builds a snapshot by
replaying a fixed range of records. The writer keeps using the live
store. The checkpointer needs memory for a second copy of the state.

Start again with the intact three commits. Suppose the writer requests
a snapshot after syncing through 3. It publishes `log-4` with a header,
closing `log-2`. While the checkpointer rebuilds the state at 3, the
app commits two more changes in `log-4`. Record 4 clears the flag and
record 5 sets it again. You can [run this handoff](reference.md#reproduce-the-snapshot-handoff)
on a copy.

To check that replay reached the requested commit, the checkpointer
compares the sequence, store identity, schema, last trace and maximum
committed time (`committed_now`) with the writer's values at 3. The app's
`rebuild` function can check the data itself. [Tasks](../../../example-apps/tasks/src/lib.rs)
decodes the rows into a private store and checks its promises before
returning a snapshot. Neither check compares rows with the live store.
A different row that still satisfies the promises can pass both checks.

The checkpointer writes `.snapshot-pending`, syncs it, renames it to
`snap-3` and syncs the directory. The journal ignores temporary files
on restart. Its *retention* rule keeps the two newest checkpoints and
enough log to replay from the older one. Here the older checkpoint is
record 2, so the checkpointer keeps `log-2` and removes `snap-1` and
`log-1`.

The dotted line marks the snapshot target, the durable sequence when
the writer requests the snapshot. Blue marks the files the checkpointer
reads: `snap-1`, then `log-2` through record 3. It writes the snapshot
to the temporary file. The writer appends to the file in orange. The
lower half shows the files after retention. Dashed outlines mark the
removed files.

![The checkpointer reads snap-1 and log-2 through record 3, then writes the temporary file .snapshot-pending. The writer appends records 4 and 5 to log-4. After publication the journal keeps log-2, snap-3 and log-4 and removes log-1 and snap-1.](images/snapshot-handoff.svg)

If the checkpointer encounters an I/O error reading a closed segment,
the writer can replace the damaged history with a snapshot of the live
durable state. If the store identity, schema, trace or time differs,
the writer stops when it receives the error.
See [background snapshot failures](reference.md#background-snapshot-failures).

## What if the app changes its schema?

An *additive change* preserves the meaning of existing data. In the
example, the new note can be absent. Startup sets its text and publishes
the new schema and complete state together in record 2.

A *declared migration* supplies Rust steps to transform old data.
The engine applies the steps in memory and checks the result before
the journal finishes writable recovery. A pending `after` run still
needs a compatible reaction and input data.

Before removing a reaction or changing its inputs incompatibly, stop
admitting new work. With the current app, use [`engine::Served`](../../engine/src/serving.rs)
to call `run_after(now, seed)` with the flow time and a random seed.
Check that `has_pending_after()` returns `false`. Sync the resulting
commits before stopping the app for the upgrade.

For a migration, the journal saves an independent copy at
`before-migration-N`, where N is the last sequence before migration.
It publishes the migrated state as one synced transition checkpoint
in a new segment before startup. A restart that finds this checkpoint
can use the new schema without repeating the steps. The rollback copy
ends at N and excludes all later writes.
[Declared migrations](../../../notes/engine/12-migrations.md) describes
how the engine selects the steps.

## Changing the journal

If you contribute to the crate, use this map to find the code and tests
for each decision.

| To change | Start here |
| --- | --- |
| Lock lifetime, append, sync, rollover and migration backup | [File journal](../src/lib.rs) and [migration tests](../tests/migrations.rs) |
| File publication and retention | [File operations](../src/files.rs) and [crash tests](../src/tests.rs) |
| Frame checks and the search after damage | [Frame reader](../src/frame.rs) and [format specification](../FORMAT.md) |
| JSON layouts and order edits | [Journal codec](../src/codec.rs), [schema codec](../../engine/src/persistence/schema/codec.rs) and [format tests](../tests/format.rs) |
| Selection of snapshots and log segments | [Recovery](../src/recovery.rs) and [order tests](../src/tests/order.rs) |
| Applying records and locating a bad row | [State builder](../../engine/src/persistence/state.rs) and [location tests](../src/tests/recovery_blame.rs) |
| Scheduling, rebuilding and repairing snapshots | [Checkpointer](../src/snapshots.rs) and [background tests](../src/tests/background.rs) |
| Command output and exit status | [Inspection](../src/inspection.rs), [entry point](../src/main.rs) and [command tests](../tests/command.rs) |

### Which files does each reader check?

The scan modes in `recovery.rs` share the frame reader. They differ
because a restart needs the latest state, while inspection also needs
the retained history.

| Mode | Caller | Scope |
| --- | --- | --- |
| `State` | Writable load and `read_state` | Start with the newest usable snapshot. Replay later segments. |
| `Closed` | Checkpointer | Use the same starting rule. Stop at the target. Reject extra data in the last segment read and reject a damaged log suffix. |
| `Inspect` | `dump` and `verify` | Scan retained files through the requested sequence. Collect order edits and transition checkpoints. Apply commits after the selected checkpoint. |
| `Log` | `log` | Decode retained records for display without building state. |

For example, inspection can report damage in `log-1` even when startup
skips it. The [persistence design](../../../notes/engine/08-persistence.md)
describes the crash model. The [snapshot design](../../../notes/engine/13-background-snapshots.md)
covers the handoff between the writer and the checkpointer.
