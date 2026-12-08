# Group commit and parallel reads

**Status: approved to build by the lead designer (2026-12-08): both,
overnight; parallel writes are for a later discussion.** Details below are
proposed and go to the advisory board (round 27) before building.

## Why

Measured on the forum benchmark (100 users, one core): flows run one at a
time on one writer, and the writer spent 29% of its time in `fdatasync`; a
non-durable control run reached 433 req/s instead of 248. About 80% of the
forum's requests only read, yet every read waits in the writer's queue
behind writes and their syncs, and the server used about two thirds of one
core. Two changes address this without touching concept code or the
language.

## Group commit

- **The rule that stays:** no answer is released before every write it
  could have observed is durable. A crash loses only writes that were never
  answered, and no answer (a write's or a read's) ever showed state that a
  crash then lost.
- **How:** the journal's append writes the record but does not sync; it
  returns the record's sequence number. A sync makes everything appended so
  far durable and reports the durable sequence. Each answer carries the
  highest sequence its flow could observe (the store's last committed
  sequence when the flow ended) and is released once the durable sequence
  reaches it. A read that observed nothing newer than the durable sequence
  is released at once.
- **Where the sync runs (proposed):** on the writer thread: after a flow,
  if no write is waiting in the queue, sync now; otherwise keep running
  queued writes and sync after at most N writes or T milliseconds, whichever
  comes first (both settings; defaults about 64 writes and 2 ms). Batching
  then comes from the queue itself, with no extra thread and no concurrent
  access to the log file. (Alternative: a separate sync thread so the writer
  runs flows while a sync is in progress; more throughput, more moving
  parts.)
- **Failure:** a failed sync stops the app, as now: every waiting answer
  fails with a fault, the server exits, and the supervisor restarts from
  disk. Those writes were never answered.
- `after` runs, the writer handle's in-process work, and the startup flow go
  through the same journal and the same rule. Snapshots stay between flows.

## Parallel reads

- **Which requests:** those the build proves cannot write (the registry's
  `writes` flag: no action reachable through steps, views, handlers, or
  reactions, and no `after` run recorded). Writes stay on the single writer,
  one at a time.
- **How (proposed):** the app sits behind a reader-writer lock. The writer
  takes the write lock only while it runs a flow in memory (not while it
  syncs); a pool of reader threads (a setting; default the number of cores
  given to the server, less one) run read-only requests concurrently under
  the read lock, each through a read flow that cannot write. A read's
  answer still obeys the durability rule above (it waits if it observed a
  write not yet synced). The lock must not let a stream of reads starve
  writes.
- **What the app needs:** read-only requests and views get a path that takes
  the app shared (`&App`), not exclusive; the app and its parts become safe
  to share between threads (no `Rc`/`RefCell` on these paths; faults
  recorded by a read go through a small lock); results are identical to
  running the same requests one at a time.

## Tests that would convince

The existing suites, the fixture replay (410 of 411) and the kill tests,
with group commit and parallel reads on; a kill test that checks no read
answer ever showed a write lost after the restart; a concurrency stress test
comparing parallel reads against a sequential run of the same requests; the
benchmark rerun (one core, and four cores against commons on four).
