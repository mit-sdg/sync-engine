# Snapshots that don't stop writes

Decided 2026-12-10 with the advisory board (round 33), for the lead
designer to comment on.

## The problem

A snapshot is written once per 64 MB of log or once a day, synchronously
between flows: the writer stops, encodes the whole state, writes and syncs
it, and continues. Every write waits: 124 ms for a million-row store, and
about 1 s for a 14 MB forum snapshot under load.

## The decision

**Build snapshots in the background from the log, with recovery's code.**

- **The writer only rolls segments over,** at a group-commit boundary, as it
  already does: sync, close the segment, create the next one with its
  header, sync the directory. It never encodes a snapshot or waits on one.
  The triggers are unchanged (64 MB, daily).
- **A checkpointer thread** takes the newest closed segment's end S, loads
  the previous snapshot plus the closed segments up to S into a private
  store through the same load path recovery uses (stopping exactly at S, and
  never opening the active segment), runs the full promise check, and writes
  `snap-S` through the existing snapshot writer: a staging file, sync,
  rename, directory sync, then today's retention rule.
- **One build at a time.** If segments close faster than snapshots are
  built, the next build skips to the newest closed segment; the lag is
  reported in sequences, and only start-up time grows with it.
- **A crash during a build** leaves the staging file, which is ignored;
  recovery starts from the older snapshot and a longer log, the existing
  fallback.
- **Nothing about durability changes:** a snapshot covers only durable
  sequences, answers never wait on it, and group commit and the release rule
  are untouched.
- **What a snapshot holds** is exactly what the log carries, through
  recovery's code: rows, identity counters, seq orders (whole, rebuilt from
  order edits), singletons, pending and failed `after` runs, request-key
  records, and the schema. Indexes are rebuilt on load. There is no second
  encoder or loader to keep in step.
- **Cost:** one extra copy of the stored state while a build runs (about
  14 MB for the forum), and replay CPU on another core.

## When the checkpointer finds a problem

- **A closed segment fails its checksum or can't be read** (damage on
  disk): the live state, which every acknowledged write is in, is still
  right. The app logs it loudly and writes one snapshot from the live state
  through the synchronous path (a single pause), so the store is
  recoverable without the damaged segment. If that fails too, the app stops,
  as for a failed sync.
- **Replay succeeds but breaks a promise:** that is an engine bug, and the
  app stops loudly with recovery's message. (Comparing a build with the
  live state at runtime isn't possible: the writer has moved past S by the
  time the build ends. Tests check that a built snapshot is byte-equal to
  one encoded from the live state at every rollover.)
- **Writing the snapshot fails** (a full disk): the log is kept, the failure
  reported, and the next rollover tries again; writes continue as long as
  the journal itself can sync.

## Stays synchronous

The first snapshot after a migration or a schema change, before serving
([migrations](12-migrations.md)).

## After the review (2026-12-10)

- **Shutdown finishes the build.** A clean shutdown waits for the build in
  progress while the live state still exists, runs any repair it asks for,
  and reports a fatal result, so a repair is never lost between the last
  commit and exit.
- **An explicit checkpoint asks the checkpointer** rather than stopping the
  app.
- **The writer never waits on the checkpointer:** the handoff at a durable
  boundary doesn't block on a lock the checkpointer holds.
- **A snapshot too large to encode** (a frame holds at most 4 GiB) is a
  lasting failure, reported with the last snapshotted sequence and the log
  kept since, not retried at full cost on every rollover. Larger stores
  need chunked snapshot frames, not built yet.
- **No production fingerprint of the live state, for now** (decided
  2026-12-10 after round 34). A replay bug that applies a change wrongly
  while passing every promise, or a writer change no change set records,
  would go unnoticed in production. Instead, tests compare the live state
  with replayed state at every rollover of every persistence test, and
  injected replay faults prove the comparison catches each kind
  ([task](tasks/replay-oracle.md)). Opus's design (an incremental 128-bit
  sum per block, stored per commit and checked by the checkpointer and
  recovery) is in `../advisors/34-state-fingerprint/2-opus.md`, for when a
  divergence escapes the tests.

## Measured (2026-12-10)

Forum benchmark at 100 clients with 4 MiB segments (six snapshots per
60-second run), before and after:

| Cores | Write p99 in snapshot windows | Longest writer pause | Requests/s |
| ---: | ---: | ---: | ---: |
| 1 | 1,728 → 57 ms | 1,764 → 30 ms | 393 → 406 |
| 4 | 1,211 → 85 ms | 1,200 → 28 ms | 389 → 394 |

A build takes 2.4 to 4.9 s on another core; snapshots trail the log by up
to about 1,400 sequences; peak process memory rose from about 490 to 667
MiB in this run. Five 300-kill soaks recovered every acknowledged write
(83,353 across 1,500 kills).

## Not chosen

- **Copy-on-write pages** shared between the writer and a snapshot thread
  (now that tables are paged): no replay, less memory, but every kind of
  stored state (pages, orders, singletons, pending runs, records) must be
  captured by hand at the boundary, a checklist that can drift from
  recovery. Revisit only if a measurement shows replay's memory or CPU is a
  problem.
- **A full clone at the barrier:** keeps a pause that grows with the state.
- **`fork`:** unsafe with threads and locks.
- **Incremental snapshots:** the log already is the incremental record.
