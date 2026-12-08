# Advisor answer, round 27: group commit and parallel reads

## 1. Group commit

**Pick: B, refined into a journal thread that owns the log file.**

- **How it works:**
  1. At commit, the writer encodes the change set, assigns the next sequence, and sends `(seq, bytes)` over a channel. It never touches the file.
  2. The journal thread loops: block for the first record, drain whatever else is queued, `write_all` the lot, `fdatasync`, then publish `durable = highest seq written`.
- **Why not A:**
  - Under A the writer sits idle during every sync. That is the 29% we measured, and with parallel reads, writes would still stall behind it.
  - B overlaps running flows with syncing. Batch size then grows with load on its own, so N and T disappear.
  - One thread owns the file, so there is no concurrent file access either.
- **The release rule is right and sufficient,** given one fact: the log's order equals commit order, so a crash loses only a suffix. Enforce that fact by assigning sequences at commit, under exclusive access.
- **What each kind of flow waits for:**

  | Flow | Watermark |
  |---|---|
  | Writing flow | its own sequence |
  | Read | the highest committed sequence while it ran |
  | Failed, faulted, or `BadInput` flow | the highest committed sequence when it started |

  The last row is easy to miss. For example, `ItemAlreadyPinned` can reveal a pin that hasn't been synced yet.
- **What breaks:**
  - Any effect that leaves the process before its watermark is durable. That means cookies (part of the answer, so covered), and any `after` run that does outside I/O: it must start only after its trigger is durable.
  - A wrong `durable` value after a failed sync (see question 3).
- **Main risk:** the journal thread publishes a sequence it hadn't written before the sync began. Read `last_written` before calling `fdatasync`, and publish exactly that value.

## 2. Parallel reads

**Granularity:** locking the whole app is right at this scale. The alternatives cost too much here:

- **Copy-on-write or persistent structures** tax every write and mean rewriting the store.
- **A replica updated by the writer** doubles memory. It also creates a read-your-writes race unless the replica is updated before answers are released, and then it is just a slower lock.

**Make the static classification a type fact.** Generate read-only requests and views as methods on `&App` (and `&` views). If the build's "can write" analysis is ever wrong, the code fails to compile instead of racing.

`App: Sync` then needs every piece of interior mutability that reads reach to be `Mutex` or atomic: fault records, the trace-id counter, any caches.

**Writer starvation:** std's `RwLock` documents no priority policy. On Linux it currently favours writers, but don't rely on that. Two std-only fixes:

1. **A turnstile.**
   - A reader locks and immediately unlocks a `Mutex<()>`, then takes `read()`.
   - The writer holds that mutex while it waits for `write()`.
   - So once the writer arrives, no new reader gets in. This is portable and about ten lines.
2. **Better: phases, with no `RwLock` at all** (see question 5).
   - The writer thread already owns `&mut App`. It alternates between running queued writes and a read phase.
   - In a read phase it lends `&App` to `std::thread::scope` workers, which drain the read queue as it stood when the phase began.
   - The borrow checker then proves no write overlaps a read.
   - Starvation is an explicit, testable policy: for example, at most K writes or T ms per write phase, and only the reads already queued per read phase.
   - Spawning threads per phase costs tens of microseconds against flows of 1–20 ms. Every read in a phase also shares one watermark.

**Caveat on the benchmark:** it ran on one core. There, parallel reads gain little beyond overlapping the sync, which B already does. Measure on the core count the forum will actually be deployed on before judging the feature.

**Main risk:** shared state that reads touch but nobody noticed, such as a lazily built index or a cache. Making `&App` the read type surfaces these as compile errors.

## 3. What's easy to get wrong when combining the two

- **The watermark:**
  - Read the committed sequence while holding shared access. It can't change during the read.
  - Release through one structure: `Mutex<(Durable, pending answers ordered by seq)>`.
  - A finished flow checks `durable` and enqueues itself under the same lock. Otherwise an answer can slip past a sync that just completed and wait forever.
  - Use tokio `oneshot` replies so async handlers never block a worker thread.
- **A failed sync:**
  - `Durable` must become a `Failed` state that never advances again, even if a later sync succeeds (the kernel may have dropped dirty pages).
  - Every pending and future waiter gets an error: the connection is closed, or a 503 with no body. They never get the answer.
  - Then the process exits.
- **`after` runs:** they are writes on the writer and get sequences in commit order. Their pending records are in the log with their trigger, so a crash loses both together. Outside effects follow the release rule.
- **`now` in reads:** a read's `now` may be earlier than a concurrent write's. Clamp it to at least the last committed `now`, so checks like `expiresAt > now` can't see time go backwards.
- **Snapshots:**
  - Take one at a barrier: stop writes, wait until `durable == committed`, then serialize with shared access. Reads may continue during it.
  - Then roll the journal to a new segment starting at S+1 on the journal thread. This avoids a snapshot that includes writes the old segment never synced.
- **Shutdown:**
  1. Stop accepting.
  2. Drain both queues, then `after` runs.
  3. Final sync, then release the answers.
  4. Exit.

  A signal that arrives during a sync must not skip the release-or-fail step.
- **Classification creep:** a session "touch" (last seen) turns every request into a write and quietly removes the gain. Check the forum's read share after classification.

## 4. Tests I would require

- **Sequential equivalence:** log `(watermark, request, now, seed, answer)` for every read under concurrent load. Afterwards, rebuild the state at each watermark from the log and re-run the read sequentially. The answers must be identical. Run the same check on write answers against their sequence.
- **Crash safety under concurrency:**
  - A fault-injecting journal that drops unsynced bytes and fails syncs at random.
  - No released answer, whether read, write, or failed, may mention state that is missing after a reload.
  - Repeat with real `SIGKILL` against the server, using a client log of acknowledgements, hundreds of times.
- **Failed sync:** after it fails, no answer is released, waiters get errors, and the process exits. A later "successful" sync releases nothing.
- **Fixture replay:** the 411 steps through the concurrent server give the same answers.
- **Starvation and fairness:**
  - Saturating reads keep p99 write latency bounded.
  - Saturating writes keep p99 read latency bounded.
- **Shutdown under load:** every acknowledged write is on disk, and nothing is released without a sync.
- **Model-checking the release structure:** optionally, `loom` as a dev-dependency on just that structure (the durable watermark plus the pending queue), because that is the one place with tricky interleavings.
- **Benchmarks:** the 100-user run on 1 core and on 4 cores. Report syncs per second, mean batch size, and the latency distribution. Expect most of the gap to 433 req/s to close on one core.

## 5. One line

Instead of a reader-writer lock, let the writer thread schedule alternating write and read phases, lending `&App` to `std::thread::scope` workers. That way the borrow checker, not a lock's fairness policy, guarantees isolation and freedom from starvation, and a dedicated journal thread owns the file.
