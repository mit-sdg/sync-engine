# Task: group commit

Plan: `notes/engine/09-group-commit-and-parallel-reads.md` (read all,
especially "Decided"). This is step 1; parallel reads come next, so shape
the release structure for them (reads will need it too) but do not build
parallel reads here.

The bar: stable, minimal, very robust. No answer is ever released before
every write it could have observed is durable; a crash loses only writes
that were never answered.

## What to build

1. **The journal splits append from sync.** `Journal::append` writes the
   record (no sync) and the app assigns its sequence at commit; a new sync
   operation makes everything appended durable and reports the durable
   sequence; the file journal (`crates/persistence`) and the in-memory
   journal both implement it. Checkpoints and snapshots happen at a barrier
   (no write running, durable equal to committed), as before through the
   writer.
2. **Watermarks:** every finished flow (request, `after` run, startup flow,
   writer-handle work) yields its watermark: a committed write, its own
   sequence; anything else (a read, a refused, failed, or faulted flow), the
   highest committed sequence when it started (for a read, the highest
   committed while it ran: today flows run one at a time, so these agree).
3. **Batching on the writer** (`crates/transport-http`): after a flow, if no
   write is waiting in the queue, sync at once; otherwise run more queued
   work and sync when the batch reaches 64 writes or its oldest unsynced
   write is 2 ms old (settings; the forum's `serve.rs` exposes them as
   environment variables). Report writes per sync in the request log
   summary or a counter readable in tests.
4. **Release in one place:** a `Mutex` over (durable sequence or `Failed`,
   pending answers ordered by watermark); a finished flow checks and enqueues
   under that lock; answers are released in the transport's reply path
   (async, `tokio::sync::oneshot` or equivalent), never holding the app or a
   worker thread; the writer is never blocked waiting for its own answers.
5. **A failed sync is permanent:** `Failed` never advances again even if a
   later sync succeeds; every pending and later waiter gets an error and
   never its answer (a 500 fault, or a closed connection; say which); the
   app stops and the server exits, as a dead writer does today.
6. **Shutdown:** stop accepting, drain queued work and `after` runs, final
   sync, release, exit; a signal during a sync does not skip the release or
   the failure path.

## Tests

- A journal whose sync can be paused or made to fail, for controlled
  interleavings: a write's answer is withheld until its sync completes; a
  later read (or a refused request, `ItemAlreadyPinned`-like) that saw the
  unsynced write is withheld too, and released after the sync; with a failed
  sync, none of them is ever released and the server exits; a read of only
  durable state is not held back.
- Batching: under continuous writes, several writes per sync (count them);
  an idle server syncs a lone write at once; the 2 ms and 64-write limits.
- The forum's kill tests (all of them) and the fixture replay (410 of 411)
  with group commit on; a kill test whose client records every released
  answer, reads included, and checks after restart that nothing it was told
  is missing.
- Persistence crash-disk tests still pass (a sync now covers several
  records; dropping unsynced bytes must still leave a prefix).

## Rules and done means

Follow `AGENTS.md`. No new dependencies. Don't commit, push, or edit
`notes/`. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
persistence and kill tests five runs in a row; report writes per sync and
throughput on the forum benchmark at 100 users on one core (the harness in
`example-apps/forum/bench/`, pinned as its README says) before and after.
