# Advisory round 27: group commit and parallel reads

You are one of three independent advisors on a Rust engine for concept design (the
"sync-engine"). Answer from this brief alone. Answer only; do not read files, run commands, or
edit anything.

## Context

- An app is concepts connected by compositions; the build generates a Rust `App` with one method
  per request and a registry. A request and the reactions it sets off run as **one flow**, one
  transaction, in memory; flows are deterministic given their time and seed. Concept code reads
  through views and never holds mutable rows.
- **Today:** one writer thread owns the `App` and runs every request, read or write, one at a
  time from a bounded queue (an HTTP transport on hyper/tokio feeds it). At commit the engine hands
  the flow's change set to a journal, which appends a checksummed record and calls `fdatasync`
  before the answer is released (one sync per writing flow). A failed sync stops the app; the
  server exits and a supervisor restarts it from disk. `after` runs (deferred reactions) are flows
  too.
- **Measured** (a course forum, 100 concurrent users, one core, about 20% writes): 248 req/s; the
  writer spent 29% of its time in `fdatasync`; a non-durable control reached 433 req/s; the server
  used about two thirds of its core. Single-request latencies are 1–20 ms.
- **The build knows statically, for each request, whether it can write** (any reachable action
  through its steps, views, handlers, or reactions, or a recorded `after` run).
- The lead designer approved building **group commit and parallel reads now**; parallel writes
  (optimistic concurrency) are for later. Priorities: correct and robust first, then performance,
  then minimal code; few dependencies.

## The proposal

**Group commit.** Rule: no answer is released before every write it could have observed is
durable (so no answer, a write's or a read's, ever shows state a crash then loses). Append writes
the record without syncing and returns its sequence; a sync makes everything appended durable;
each answer carries the highest sequence its flow could observe and waits until the durable
sequence reaches it. **Where the sync runs:** (A) on the writer thread: after a flow, if no write is
waiting, sync now; otherwise run up to N more queued writes or T ms, then sync (defaults about 64
and 2 ms); no extra thread, no concurrent file access. (B) A separate sync thread, so the writer
keeps running flows during a sync.

**Parallel reads.** Read-only requests run concurrently on a pool of reader threads under the read
side of a reader-writer lock over the `App`; the writer takes the write lock only while running a
flow in memory (not while syncing). Reads obey the durability rule (a read that saw an unsynced
write waits for it). Requires the app to be shareable across threads and a shared-access path for
read-only requests and views; faults recorded by reads go through a small lock. Writer starvation
must be prevented.

## Questions

1. Group commit: A or B (or other)? Is the release rule right and sufficient? What breaks?
2. Parallel reads: is a reader-writer lock over the whole app the right granularity for this scale,
   or would you do something else (snapshots, copy-on-write, a read replica updated by the writer)?
   How do you prevent writer starvation with the standard library's lock (no new dependency if
   possible)?
3. Interaction: anything in combining the two that is easy to get wrong (ordering, the watermark,
   `after` runs, snapshots, shutdown, a failed sync while reads wait)?
4. The tests you would require before trusting it.
5. One line: anything you would decide differently from everything proposed.
