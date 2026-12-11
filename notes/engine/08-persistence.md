# Persistence

A file journal saves the app's committed state on one machine. A restart
rebuilds the in-memory store from disk. On a local file system that honors
sync, a crash leaves every acknowledged change recoverable and each
committed flow applies in full.

## From flow to log

A flow that changes stored state produces a change set at commit. It
contains the new values of changed rows, singletons, and subset
memberships, removed rows, advanced identity counters, seq order edits,
and changes to pending and failed `after` runs and request-key records.
An `after` run's effects and its removal from the pending queue commit
together. A refusal or a fault rolls back the flow's changes. A committed
error can carry changes.

The journal appends the change set as one checksummed record in commit
order. The record carries the request name, flow time, and trace id for
inspection. Replay applies the changes directly, so concept code,
reactions, and random inputs are unnecessary when rebuilding state.

Written rows, singletons, and pending payloads must survive encoding and
decoding unchanged. An encoding failure before writing faults the flow.
A journal write or sync failure stops the writer. Direct app calls sync
before returning by default. The HTTP writer can sync several commits
together. Read replies also wait if they observed an unsynced commit.
[Group commit and parallel reads](09-group-commit-and-parallel-reads.md)

## On disk

The data directory holds `LOCK`, numbered log segments `log-<seq>`, and
snapshots `snap-<seq>`. Every numbered file starts with a header that
identifies the format, store, and schema. A frame has a payload length,
its complement, a sequence, and a synced-through sequence. CRC32C
covers the length, the two sequences, and the payload.

Payloads use the engine's wire values in JSON. Rows are keyed by field
name. Identities use stable origin names, and tagged values preserve
decimals and large integers. A snapshot holds the entire stored state at
one sequence. Indexes are rebuilt on load. Staging files publish by sync,
rename, and directory sync. See the
[journal format](../../crates/persistence/FORMAT.md).

Tasks builds routine snapshots from closed segments. Normal
retention keeps a previous recoverable snapshot and the log needed to
replay from it. [Background snapshots](13-background-snapshots.md)

## Starting

1. Open the journal and take the lock. A file journal creates a store
   only with `OpenMode::CreateIfMissing`.
2. Restore from the newest usable snapshot and replay subsequent segments
   in sequence. A damaged snapshot frame can fall back to an older base
   if the required log is present. A gap, wrong store id, or invalid
   decoded record refuses startup.
3. Restore under the app's schema, applying any declared migrations.
   The engine checks typed values and promises over the resulting state.
   Newly added required state can be initialized by the startup flow on
   an additive upgrade.
4. Run the startup flow before serving. Creation publishes initial state
   and the first startup flow together. An additive schema change
   publishes a full checkpoint as the startup record in a new segment.
   A declared migration publishes its checkpoint before startup.
   [Declared migrations](12-migrations.md)

A failed replay reports the offending record. A later checkpoint does not
clear an error from a record already replayed. Row values and the other
promises are checked over the final state, and a failure there names the
last record that wrote the row or singleton at fault (the later write, for
a uniqueness collision), or the snapshot or checkpoint when no record
touched it. Recovery remembers that writer beside each replayed row.

## One process at a time

The journal takes an exclusive operating-system lock on `LOCK` before
loading files. A second writer is refused. The operating system releases
the lock if the process dies. Deploys stop the old process before starting
the new one.

## The fault model

A crash can tear any part of a batch appended after the last completed
sync. Each frame records the durable sequence at append time. At the
first damaged ordinary frame in the last segment, recovery scans the
suffix for later checksummed frames. If one says the damaged sequence was
already synced, recovery refuses to open the store. Otherwise recovery
can use the prefix and truncates and syncs the damaged suffix before
appending. The warning names the affected sequence or range. Damage to
the creation record, a known schema transition's first record, or a closed
segment prevents tail repair.

Disk corruption after a successful sync is outside the crash model.
Damage to the last synced batch can look like a torn unsynced batch if
the suffix contains no evidence of the completed sync.

## Changes to the app between runs

The stored schema records concept instances, blocks, their identity
sources, field types, nested rows, stages and their defining fields,
unique keys, and stored value normalization versions. The compatibility
check follows declared aliases and preserves the meaning of existing
declarations. A new declaration, optional field, collection field,
classification value, or additional origin for a parameter can be
additive. A new unique key must pass the full promise check against the
restored data. Removing a unique key, changing field optionality or type,
or changing a stored value's normalization calls for a declared migration.
The migration operations also place limits on which changes can load.

Each pending `after` run needs a compatible reaction and payload schema
and must decode under the app. Drain pending runs with the app that
already accepts them before an incompatible upgrade. Failed runs are
stored as history independently of the current reaction definition.

## Backups and inspection

Use the read-only `persistence` command against a data directory or a
backup copy.

| Command | Result |
| --- | --- |
| `dump <directory> [--until <sequence>]` | Stored state as JSON through a retained sequence, with retained order edits and schema transitions. |
| `log <directory>` | One JSON object per retained record with its sequence, request, time, and trace, plus order edits or a transition checkpoint when present. |
| `verify <directory> [--expect <sequence>]` | Checks that the stored prefix can be recovered and reports its last sequence. `--expect` requires at least the given sequence. |

A copy taken while serving can race with journal publication or
retention. Verify the copy and use an independently recorded sequence
to check how far it reaches. A recoverable torn suffix gives a warning
and leaves inspection read-only. Verification checks journal structure,
counters, required singletons, and seq orders. The app checks its full
promises when it starts. New journal files use owner-only permissions.

## Crate boundaries

`engine` owns the change sets, snapshots, schema descriptions, replay, and
the `Journal` trait. The generated app takes an optional journal in
`StartOptions`. `persistence` implements the file journal and the inspection
command. `transport-http` runs the writer and holds replies until the app's
durable sequence reaches their watermarks. Fault traces are recorded
outside the journal.

## Sequence order

A change set records a `seq`'s order as edits. Edits name members, so a
move writes one member and its destination even in a long seq.

- **In memory**, the paged identity index stores `u64` order tags.
  Appends use gaps of up to 2^32. When a move runs out of tag space,
  list labeling respaces the smallest aligned block with room under its
  density threshold. Field and stage
  lookups return results in tag order. While tags follow identity order,
  matches can stream directly from the identity index.
- **On disk**, edits append a member, move it before another member or to
  the end, or remove it. Savepoint rollback discards its edits. The
  creation record describes the final order as appends. Snapshots and
  checkpoints keep ordered members and recovery assigns fresh tags.
- **At commit and replay**, an append requires an absent member. Moves
  and removals require present members. A move's anchor must be present
  and distinct from the moved member. After the edits, order membership
  must match row membership for each affected identity. The journal checks
  identities against their counters. A checkpoint has one order per seq
  and that order is a permutation of its rows.
- **At a schema transition**, the record carries the checkpoint instead
  of changes. The inspection commands show that checkpoint.

## Persistence tests

The file journal tests exercise interrupted creation, group commit,
snapshot publication and pruning, and schema transition. They check
that acknowledged state survives and that replay can fall back after
snapshot damage. Tasks also runs the same journaled workload in process
and through HTTP. [Tasks replay test](../../example-apps/tasks/tests/file_server/replay.rs)

## Open questions

- Measure the cost of whole-row writes for rows with collection fields.
- Decide how to retain growing histories such as failed `after` runs and
  expired sessions.
- Consider storing orders per parent when a workload needs them.
