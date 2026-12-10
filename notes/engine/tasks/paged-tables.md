# Task: tables that give memory back

Tables store rows in dense vectors indexed by identity number
(`crates/engine/src/table/rows.rs`). A removed row leaves an empty slot, and
identities are never reused, so a table with churn keeps one slot per
identity it ever allocated, each the size of a row. Sessions, Timing jobs
(one per session), and request-key records (one per keyed write, pruned
after 24 hours) all churn: a long-running server's memory grows with its
history instead of its live state, and snapshots scan the empty slots.

## Decided (2026-12-10, after the request-keys review)

- **Pages.** Each origin's slots live in fixed-size pages (1,024 slots); a
  page is allocated when a row is first written in it and freed when its
  last row is removed. The page directory costs a pointer per 1,024
  identities, so it stays negligible. Lookup stays O(1); iteration and
  snapshots skip absent pages. Far-away identities keep the existing sparse
  rule.
- **Nothing else changes:** identities, counters, order, the journal, and
  snapshots are as before (snapshot bytes don't change).

## Tests that must pass

- Inserting and removing a million rows with a constant few hundred live
  keeps the table's allocated pages bounded (assert on a page count the
  table reports in tests, not on process memory).
- Removing the last row of a page frees it; rolling back a flow that
  removed it restores the row; reading, iterating, and snapshotting across
  freed pages give the same results as before.
- The existing workspace, persistence, and crash tests, five runs in a row.

## Measure

Single core, the forum benchmark at 1, 10, 50, and 100 clients, before and
after (median of three runs): requests per second and write p99. Another
worker may be benchmarking on this machine; run only when no other forum
benchmark is running (`pgrep -af bench`), and wait otherwise.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
dependencies. Don't commit, push, or edit `notes/`. No legacy code.
Workspace tests, clippy with `-D warnings`, `fmt --check`, docs. Report what
changed, net lines, and the measurements.
