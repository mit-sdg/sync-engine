# Task: persistence step 3, the forum on a data directory

Plan: `notes/engine/08-persistence.md` (approved). Steps 1 and 2 are merged:
the engine's change sets, snapshots, `Journal`, and the `persistence` crate
(`persistence::open(directory)`, the `persistence` command). This step makes
the forum a persistent server and proves the plan's last guarantees.

The bar: **stable, minimal, very robust**; every acknowledged write survives
any crash.

## What to build

1. **`serve.rs` with a data directory.** `FORUM_DATA_DIR` names it and is
   required; running in memory needs the explicit `FORUM_IN_MEMORY=1` (with
   a warning at start), so a forgotten setting never loses data silently. A
   journal failure stops the server with an error, as a dead writer does.
2. **Snapshots on a schedule**, decided by the host: daily and after the log
   grows by a configurable size (default 64 MB), through the writer (the
   transport's writer handle, or the journal reporting its size); not during
   a flow. Report the pause.
3. **The forum README:** the data directory (local disk, owner-only
   permissions), backups (copy the directory while running, then
   `persistence verify`), restoring (to an empty directory; `dump --until
   <seq>` to inspect a point in time), deploys (stop, then start; a second
   process is refused), what happens when the app changes between runs
   (additive changes accepted; the rest refused with a message), and what to
   do when a start is refused.

## Tests

- **Kill tests under load:** start the forum binary on a temporary data
  directory (under `/mnt/dev-temporary/sync-engine/scratch/`), drive
  concurrent requests through HTTP (threads, replies, reactions, logins)
  while recording every acknowledged answer, `SIGKILL` the process at a
  random moment, restart it, and check that every acknowledged write is
  there (read it back through the API) and that the promise check passed.
  At least 30 rounds in the test suite; a longer soak (hundreds of rounds)
  as an ignored test the reviewers can run.
- **The fixture replay over HTTP on a data directory,** with a server
  restart at random steps: 410 of 411 as before.
- **Scale:** a synthetic data directory of about a million change sets (built
  through the journal, not through requests) starts within a budget (say 2
  seconds on this machine, release build); measure and report start-up time,
  snapshot size and pause, and sync latency per writing flow under load (an
  ignored or bench test; record the numbers in the forum README).

## Rules and done means

Follow `AGENTS.md`. No new dependencies. Don't commit, push, or edit
`notes/`. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
the kill tests pass five runs in a row.

## Report back

`serve.rs` in full, the measured numbers, the kill-test design, and
judgment calls.
