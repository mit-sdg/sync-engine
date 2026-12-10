# Task: prove replay matches the live state, in tests

Decided 2026-12-10 after advisor round 34 (`notes/advisors/34-state-fingerprint/`,
`notes/engine/13-background-snapshots.md`, "After the review"). No
production code changes behavior; this is test machinery plus test-only
injection points.

## What to build

- **A live-state oracle for tests.** At every log rollover in persistence
  tests (and at the end of each test that uses a store), capture the live
  state's canonical snapshot encoding at that sequence S while the writer
  holds the boundary, and compare it with (a) the snapshot the background
  checkpointer builds at S and (b) a store recovered at S in a fresh load.
  Compare canonical logical state: block and identity names, row values,
  subset membership, singleton presence, seq order, identity counters,
  pending and failed `after` runs, request-key records and the pruning
  cutoff; bind it to the store id, schema, sequence, committed time, and
  trace high-water mark; exclude page layout and indexes. A difference
  names the first differing block and identity.
- **Use it widely:** the engine's persistence tests, the forum's fixture
  replay and kill tests, migrations, and background snapshots, not only the
  forum fixture.
- **Test-only injection points in replay** (compiled only in tests) that
  apply one change wrongly while every promise still holds.

## Tests that must pass

The oracle catches, naming the block and identity:

- two members of a seq swapped after their edits are applied;
- an optional field silently reverted to an earlier valid value;
- a subset membership dropped (a plain subset, so no promise breaks);
- an identity counter left behind or ahead;
- a pending `after` run left in place after its run finished;
- edits undone by a nested savepoint rollback that replay applies anyway;
- a request-key record that pruning should have removed;
- a difference across a migration boundary;
- and a test-only writer bypass that changes a row without recording it in
  the change set.

The existing workspace, persistence, and crash tests still pass, five runs
in a row; report how much the oracle adds to the test suite's run time.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
dependencies. Don't commit, push, or edit `notes/`. No legacy code. Nothing
added to production behavior or cost: injection points and the oracle exist
only in test builds. Workspace tests, clippy with `-D warnings`, `fmt
--check`, docs. Report what you built, net lines, and decisions you made.
