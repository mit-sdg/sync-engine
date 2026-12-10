# Task: background snapshots

Build `notes/engine/13-background-snapshots.md` (read it first; it is the
design): rollover on the writer, a checkpointer thread that builds `snap-S`
from the previous snapshot and the closed segments through recovery's load
path and snapshot writer, the problem handling it describes, and removing
the writer's snapshot barrier. Snapshots after a migration or schema change
stay synchronous.

## Tests that must pass

- **Equality:** a snapshot built by the checkpointer at S is byte-equal to
  one encoded from the live state at S, checked at every rollover while the
  forum's fixture replay runs with small segments; recovering from it plus
  the later log equals the final live state. Include a deleted highest
  identity, seq moves, a claimed message, a timer job, and a pruned request
  key.
- **The writer doesn't wait:** with the checkpointer blocked, writes keep
  committing and rolling over; the next build skips to the newest closed
  segment.
- **Crash points:** a kill during the load, while writing the staging file,
  before and after the rename, and during retention recovers to a state
  containing every acknowledged write.
- **Problems:** a closed segment damaged on disk is logged and repaired by
  one synchronous snapshot from the live state; a replay that breaks a
  promise stops the app with recovery's message; a failed snapshot write
  keeps the log and retries at the next rollover.
- The existing persistence and crash tests and the kill soak with frequent
  rollovers, five runs in a row.

## Measure

The forum benchmark with segments lowered to 4 MB so runs cross many
rollovers, on one core and on four: write p99 and the longest write stall in
windows containing a snapshot, before and after (target: about one sync);
throughput; peak extra memory during a build; build time; snapshot lag. Run
only when no other forum benchmark is running (`pgrep -af bench`).

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
dependencies. Don't commit, push, or edit `notes/`. No legacy code. No
`unsafe`. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs.
Report what you built, net lines, decisions you made, and the measurements.
