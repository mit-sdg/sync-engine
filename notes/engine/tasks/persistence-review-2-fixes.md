# Task: persistence, second review's fixes

Two fresh reviewers (Astra, Opus) read the whole milestone at 937666a2; their
answers, with reproductions (in their scratch directories), are in
`/mnt/dev-temporary/sync-engine/scratch/review-persistence-2/answers/`. Plan:
`notes/engine/08-persistence.md`, including the new "The fault model" and
the decisions below. Every fix gets the reviewer's reproduction as a
regression test. The bar: no acknowledged write lost, changed, or half
applied; a crash at any moment leaves data that loads.

## Durability (must fix)

1. **Every advanced counter is durable.** At each commit, add a counter
   change for every origin whose in-memory counter differs from the durable
   one (an identity allocated in a refused flow and later stored anywhere:
   a parameter-set key, a field value, a subset). Remove the per-row number
   scan and the snapshot's durable-counter override. One identity rule for
   startup and `verify` (they accept exactly the same stores; add a test).
2. **The fault model's tail rule** ("The fault model" in the plan): from the
   first bad frame to the end of the last segment is a torn tail, truncated,
   only if no valid frame with a later sequence exists anywhere after it
   (scan for one); otherwise refuse. Zero-filled and garbage tails are torn
   tails. Extend `CrashDisk` so unsynced bytes can persist as a prefix,
   zeros, or garbage. Regressions: Astra's damaged length with a valid frame
   after (refuse), and Opus's zero tails of 20, 512, and 4096 bytes and a
   final frame starting with 30 zero bytes (truncate).
3. **An identity's kind is checked before writing:** a stored identity whose
   kind the decoder would refuse on load fails the flow before append
   (Astra's raw `Ref` case).
4. **An encoding failure faults the flow, not the server:** a deterministic
   `JournalError::Encoding` (nothing written) faults only that flow; I/O
   failures still stop the app.
5. **Replay equality compares live counters** (not the durable ones the
   snapshot reports), so counter drift shows.

## Changes between runs

6. **Accept pure extensions** (decided): a new classification value, and an
   identity field or parameter that accepts more kinds. Keep refusing
   relaxations of a promise (a required field or singleton made optional, a
   removed unique key or containment) until declared migrations exist.
7. Astra's three cases: a rename whose old name is reused by a new field in
   the same block is refused as ambiguous (or produces a checkpoint the next
   start opens; refusing is simpler); an origin alias keeps rows and
   counters under one stored origin name on disk (the standalone reader
   needs no mapping); a containment rule wholly between new declarations is
   accepted.
8. Messages name the actual change (optionality, collection, classification
   values, identity kinds), and a removed instance says "removed".

## Operating

9. The daily snapshot uses the earliest timestamp among commits not yet in
   a snapshot (a clock corrected backwards no longer postpones it).
10. **The forum README:** the `verify --expect` workflow (record the live
    store's sequence with `persistence verify` before copying, then verify
    the backup against it; the copy step stops on any failure); back up
    before deploying a schema change (the old binary refuses the newer
    schema, so rollback means restoring); a damaged middle record: the
    diagnostic gives file and offset, and how to cut there and verify,
    keeping everything before it; stray files in the data directory refuse a
    start; stop the old server before promoting a restored directory.
    Note that kill tests cannot detect a missing `fsync` (the page cache
    survives `SIGKILL`); the crash-disk tests cover syncing.

## Smaller

Fold records into block state as they are read at startup (drop
`StartupLog`/`Scan::Startup` unless memory measurements justify them; keep
the alias ordering right); a bytewise CRC table instead of slicing-by-8;
drop the decimal-string encoding of metadata integers above 2^53; compile
the inspection reader once through a narrow library entry. Keep the
explicit unlock (a forked child must not keep the lock).

## Tests

The kill tests check exact counts (an extra duplicate effect fails), the
child binds port 0 and reports its address (no port race), and deadlines
leave room for a loaded machine. Unacknowledged writes are all or nothing.

## Rules and done means

Follow `AGENTS.md`. No new dependencies. Don't commit, push, or edit
`notes/`. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
persistence and kill tests five runs in a row; the forum replay 410/411.
Report line counts after.
