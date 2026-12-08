# Task: journal order edits, not whole orders

Decision: `notes/engine/08-persistence.md`, "Order edits" (advisor round
28, `notes/advisors/28-order-edits/`). Read both advisor answers.

## What to build

1. Change sets record a `seq`'s order as the flow's committed positional
   edits, as the decision says; replay applies them; snapshots unchanged.
   Journal format v5 (`crates/persistence/FORMAT.md` updated); v4 stores
   refused with the recreate message.
2. The O(k) check at commit (an inconsistent change set faults its flow
   before anything is appended) and at replay (refuse, naming file, offset,
   and sequence), and one full permutation check at the end of loading.
3. `dump`, `log`, and `verify` show the edits.

## Tests

- Replay equality after interleaved inserts, moves, removals, and
  savepoint rollbacks (a rolled-back nested edit is not recorded).
- The two holes as tests, at commit and at replay: an insert duplicating a
  member; a created and a deleted row with no order edits.
- Bytes journaled for one append stay flat as the table grows (a test).
- The fixture replay (410 of 411), the kill tests, the crash-disk tests.

## Measure and report (don't change)

On the forum benchmark at 100 users, one core and four, two runs each,
quiet machine: bytes per change set by request before and after, log
growth per second, checkpoints per hour at that rate, throughput and
read and write p50/p95/p99 (whole window and after 2 s), writes per sync.
Then list the change kinds whose size grows with the data (rows with
collection fields, unpruned history), with sizes measured on the
benchmark store.

## Rules and done means

Follow `AGENTS.md`. No new dependencies. Don't commit, push, or edit
`notes/`. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
persistence and kill tests five runs in a row.
