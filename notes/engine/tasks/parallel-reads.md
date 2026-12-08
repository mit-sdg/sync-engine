# Task: parallel reads

Plan: `notes/engine/09-group-commit-and-parallel-reads.md` (read all,
especially "Decided"). Group commit (step 1) is merged: answers already
carry watermarks and wait in the transport's reply path for durability.
This step lets read-only requests run concurrently.

The bar: stable, minimal, very robust. A read run in parallel gives exactly
the answer it would give run alone at the state it saw; no read starves
writes; nothing changes for concept code or the language.

## What to build

1. **Read-only requests and views on `&App`.** `codegen` generates every
   request the build proves cannot write (the registry's `writes == false`)
   and every view as a method taking the app shared (`&self`), running a
   read flow that cannot write; the registry entry carries the shared path
   for those requests. If a request marked read-only reaches anything that
   needs `&mut`, the generated code must fail to compile (add a compile-fail
   test).
2. **`App: Sync`.** Everything a read reaches that changes (fault records,
   the trace counter, any cache) is behind a `Mutex` or an atomic; no `Rc` or
   `RefCell` on these paths; a static assertion that the generated app is
   `Send + Sync` (the forum's and the Blog app's).
3. **A read's time:** a read's `now` is at least the last committed `now`.
   Its watermark is the highest committed sequence while it ran.
4. **The transport:** the app behind `std::sync::RwLock` with a turnstile (a
   `Mutex<()>` the writer holds while it waits for the write lock; every
   reader takes and releases it before taking the read lock), so a stream of
   reads cannot starve writes. The writer holds the write lock only while
   running a flow in memory, never while syncing. A pool of reader threads
   (a setting; default: the cores available to the process, less one, at
   least one) takes read-only requests from their own bounded queue (full:
   503, as for writes). Writes, `after` runs, the writer handle's work,
   snapshots, and shutdown stay on the writer. The forum's `serve.rs`
   exposes the reader count.
5. **The writer's batching rule, now that reads leave its queue:** sync at
   once when no write is waiting, otherwise after 64 writes or 2 ms (as
   group commit built it). With reads on their own threads, the writer's
   queue holds only writes, so batches can grow; measured before this step
   (reads still serial on the writer): 1.44 writes per sync and only 5.5%
   more throughput, because a read sat between most writes.
6. **Shutdown:** stop accepting, drain both queues, then as before.

## Tests

- **Sequential equivalence:** under concurrent mixed load on the forum,
  record every read's (watermark, request, `now`, answer); afterwards rebuild
  the state at each watermark from the journal and re-run each read alone:
  identical answers.
- **No starvation:** a flood of reads keeps write latency bounded (a p99
  bound with generous slack), and a flood of writes keeps read latency
  bounded.
- **Reads run during a sync:** with a paused sync (group commit's test
  journal), reads of durable state complete and are released while the
  writer waits on the disk.
- The fixture replay (410 of 411) through the concurrent server; the kill
  tests; the group-commit interleaving tests, all still passing; a
  compile-fail test for a write reached from a read-only path.

## Rules and done means

Follow `AGENTS.md`. No new dependencies. Don't commit, push, or edit
`notes/`. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
the concurrency and kill tests five runs in a row. Report the forum
benchmark at 100 users on one core and on four cores (pinned as the bench
README says), throughput and read and write p50/p95/p99, against the
group-commit numbers.
