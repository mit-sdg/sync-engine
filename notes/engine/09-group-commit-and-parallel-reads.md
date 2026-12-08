# Group commit and parallel reads

**Status: approved to build by the lead designer (2026-12-08): both,
overnight; parallel writes are for a later discussion.** The details were
settled after advisor round 27
([../advisors/27-group-commit-parallel-reads/](../advisors/27-group-commit-parallel-reads/):
Opus 5.5, GPT-6.2 Astra); see "Decided" at the end.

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

## Decided (2026-12-08, after round 27)

Both advisors agreed on the release rule, the whole-app lock, and the
failure handling; they differed on who syncs, decided below.

- **The writer syncs** (Astra's pick, option A): after a flow, sync at once
  if no write is waiting; otherwise keep running queued writes and sync when
  the batch reaches 64 writes or its oldest unsynced write is 2 ms old
  (settings). With parallel reads, reads keep running during the writer's
  sync (the writer releases the app before syncing), so only writes wait.
  One owner for the file, snapshots, and checkpoints. A separate journal
  thread that overlaps flows with syncing (Opus's pick) is the next step if
  measurements call for it.
- **What each answer waits for** (its watermark): a write, its own
  sequence; a read, the highest committed sequence while it ran (read under
  shared access); a refused, failed, or faulted flow, the highest committed
  sequence when it started (`ItemAlreadyPinned` or a `NotFound` can reveal
  an unsynced write). Sequences are assigned at commit under exclusive
  access, so the log's order is commit order.
- **Release in one place:** a `Mutex` over (durable sequence or `Failed`,
  pending answers by sequence); a finished flow checks and enqueues under
  that lock (no answer slips past a sync that just finished). Answers wait
  in the transport's reply path (async), never holding the app or a reader
  thread.
- **A failed sync is permanent:** the state becomes `Failed` and never
  advances, even if a later sync succeeds; every pending and later waiter
  gets an error and never its answer; the process exits.
- **Reads are a type fact:** read-only requests and views are generated as
  methods on `&App`; if the build's "can write" analysis were wrong, the code
  would not compile. Everything a read reaches that changes (fault records,
  the trace counter) is behind a `Mutex` or atomic, so `App: Sync`.
- **The lock:** `std::sync::RwLock` with a turnstile (a `Mutex<()>` the
  writer holds while waiting for the write lock, which every reader takes
  and releases before reading), so a stream of reads cannot starve writes.
  The writer holds the write lock only while running a flow in memory.
- **A read's `now`** is at least the last committed `now`, so time never
  goes backwards for a reader.
- **Snapshots** at a barrier: no write running and durable equal to
  committed; reads may continue. **Shutdown:** stop accepting, drain both
  queues and `after` runs, final sync, release, exit.
- **Tests:** a journal whose sync can be paused or made to fail, for
  controlled interleavings (a read that saw an unsynced deletion is withheld
  until the sync, and never released if it fails); sequential equivalence
  (reads under concurrent load re-run sequentially at their watermark give
  the same answers); bounded write latency under a flood of reads; the
  fixture replay through the concurrent server; kill tests where no released
  answer shows state missing after restart; the benchmark at one and four
  cores with syncs per second, mean batch size, and the latency
  distribution.

## After the review (decided 2026-12-08)

Two reviewers (Astra, Opus) read both steps
([task](tasks/concurrency-review-fixes.md)); both confirmed the release
rule, the failure path, and the compile-time read guarantee, and found
these, now decided:

- **Time order:** the writer takes a flow's `now` after taking the write
  lock, so no reader can answer at a later time without a write that then
  commits at an earlier one. Reads take only the clock (a read flow cannot
  use a seed).
- **The batching rule:** under a backlog, sync after 64 writes or 10 ms (2
  ms synced about two writes at a time; measured: 425 against 393 req/s
  at four cores, read p99 unchanged). A pending `after` run counts as a
  waiting write.
- **A torn batch.** A crash can now damage any part of what was appended
  after the last sync, so a damaged frame followed by an intact one is a
  normal outcome. Each frame records the durable sequence when it was
  appended ("synced through", inside the checksum; format v4; v3 stores
  are refused with a message to recreate them). At the first damaged
  frame k of the last segment, recovery examines every later valid frame:
  if any says synced through k or later, k was acknowledged and recovery
  refuses; otherwise it truncates from k (an unsynced batch) and the
  warning names the dropped sequences. Segments rotate only at a barrier,
  so a batch never spans two. Damage to the last synced batch, outside
  the fault model, cannot be told from a torn one and costs up to a batch
  rather than one record. Considered: one frame per batch written at sync
  (Opus's preference; it keeps today's tail rule but changes append, sync,
  and the frame-to-record mapping, while the forward scan, the checksummed
  prefix, and the synced truncation that make this rule safe already
  exist).
- **A request's `after` runs finish before its answer is released:** the
  writer runs them (and the runs they queue) before registering the
  answer, whose watermark then includes them; the same for committed
  errors and `WriterHandle::run`. A read sent after the answer sees the
  runs' writes. Other clients may see the state between a flow and its
  runs, as between any two flows (Opus suggested holding the write lock
  through the runs; declined, since runs are separate flows by design and
  a long chain would then block every read). A run that can neither
  finish nor record its failure fails the waiting answer and stops the
  server with an error.
- **Smaller:** a sync inside in-process work brings the release up to
  date; no app thread can wait on the writer; the turnstile stays (the
  standard `RwLock`'s policy depends on the platform); the paused-sync kill
  test fails if reads are released early (a random SIGKILL cannot: written
  bytes survive it in the page cache, so only a held-back journal or a
  machine crash loses them). Hand-written concept or computation
  code with its own interior mutability could change state on a read;
  the forum has none.

## After the re-review (decided 2026-12-08)

- **What a client hears when the server stops with its answer waiting.**
  With group commit a flow can commit in memory and the server stop before
  the sync, so "nothing was committed" is no longer always true. A request
  whose flow did not commit (a read, a refusal) still gets the 500. A
  request whose flow committed gets `"committed": true` with the 500 if its
  commit is durable, and otherwise its connection is closed with no
  answer, which the client already treats as an unknown outcome (never
  retried blindly). This amends the transport's "Outcomes" rule.
- **Time never goes backwards across a restart:** the writer's clock starts
  at the recovered last committed time, so writes and `after` runs are
  clamped like reads, and the time the transport reports for a read is the
  clamped one.
- **`Served::has_pending_after` has no default:** an app adapter must say how
  to see its pending runs, so none can skip them silently.
- **A run that can neither finish nor record its failure** stops the server
  at startup as well; the message names the run and its fault.
