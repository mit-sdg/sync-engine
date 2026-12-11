# Background snapshots

The forum builds snapshots from closed log segments. It uses recovery's
replay path, so a snapshot covers the same stored state that a restart
can rebuild. Requests wait for journal durability. The checkpointer can
build and publish a snapshot while requests continue.

## From rollover to snapshot

1. At a durability boundary, the writer publishes a new log segment with
   a synced header and syncs the directory. The forum rolls over when
   the active segment reaches 64,000,000 bytes by default, or when its
   earliest commit time is a day old. An explicit checkpoint can request a
   rollover at the current durable sequence.
2. The writer hands the closed segment's end sequence to the
   checkpointer. If the mailbox is busy, the writer keeps the target and
   tries again at a later boundary. One build runs at a time, and a newer
   target can take the place of a waiting build.
3. The checkpointer loads a usable snapshot and replays closed segments
   through the target sequence. The next active segment starts after
   that sequence. For the forum, the rebuild callback restores a private
   store and checks its promises without running application flows.
4. The checkpointer syncs a staging file, publishes it as `snap-<sequence>`,
   and syncs the directory. It then retires files older than the previous
   checkpoint generation. A schema transition record counts as a
   checkpoint. Recovery ignores staging files and can use the retained
   checkpoint and log after an interrupted build.

A snapshot holds rows, identity counters, whole seq orders, singletons,
pending and failed `after` runs, request-key records, and the schema.
Indexes are rebuilt when the app restores its state. Replay uses CPU on
the checkpointer thread and needs memory for a private store while the
live store continues. The completion message reports the build time and
the lag behind the writer in sequences. A longer lag leaves more log to
replay at startup. [Persistence](08-persistence.md)

## When the checkpointer finds a problem

| Problem | Result |
| --- | --- |
| The closed history has a read or corruption error, or ends before its target | The writer publishes a synchronous snapshot from the live state at a durable boundary and retires the damaged history. A failed repair stops the app. |
| Replay metadata differs from the target, or the rebuilt state fails its checks | The checkpointer reports a fatal error and the writer stops. |
| Writing or publishing a snapshot fails | The checkpointer reports the error. The log remains available. The next rollover can try again. |
| The snapshot cannot be encoded, for example because the payload exceeds the frame size limit | The checkpointer reports the last saved sequence and retained log size. Automatic builds are suspended. An explicit checkpoint can try again. |

The checkpointer compares the store id, schema, last trace, and committed
time against the target. A replay bug can still produce different data that
satisfies every promise. Persistence tests compare live state with replayed
state and check that the comparison detects injected divergence.

## Checkpoint paths

An explicit checkpoint needs a durable sequence. With the background
journal it queues the build and returns. A journal opened without
background snapshots writes an explicit snapshot from live state.

A migration or an additive schema change publishes its transition
checkpoint synchronously in a new log segment before serving. A clean
shutdown waits for the checkpointer to finish and handles any repair or
fatal result while the live state is still available.
[Declared migrations](12-migrations.md)

## Not chosen

- Copy-on-write pages require capturing every kind of stored state at the
  boundary. Revisit if replay's memory or CPU cost warrants it.

## Open questions

- Chunk snapshot frames for stores whose encoded payload exceeds the
  frame limit.
- Consider a fingerprint of live state if a replay divergence gets past
  the test comparison.
