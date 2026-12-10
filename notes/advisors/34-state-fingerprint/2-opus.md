# Round 34 · Opus 5.5 (condensed faithfully from its answer)

**Verdict:** worth building in a small form (about 250 lines), mainly for the test-mode check.

1. **Worth it.** Two kinds of bug go unnoticed today: replay applying a change set wrongly (an order edit,
   a counter, a membership, a page) without breaking a promise; and the writer changing state the change
   set never records (the "forgotten kind of state" risk, renewed by every feature). An incremental
   fingerprint catches the first at runtime; only a full recomputation over the live state catches the
   second, affordable per commit in tests, not in production.
2. **Mechanism.** F is the wrapping sum mod 2^128 of `H(kind, block, key, canonical bytes)` over every
   entry: rows (including subset rows, pending and failed `after` runs, request-key records) as the stored
   `Value` encoding already produced; subset membership without rows as `(block, id)`; singletons; identity
   counters as `(origin, counter)`; seq orders as the set of adjacent pairs with a head sentinel (O(1) per
   edit). A 128-bit hash kept beside each entry (a parallel array per page) is subtracted and replaced at
   commit. A hand-written stable hash (SipHash-2-4 twice with fixed keys), not `DefaultHasher` and not
   summed CRCs. One sum per block, so a mismatch names where. Not a hash chain over change sets (that
   checks the log, which CRCs already do).
3. **Where.** 16 bytes per commit frame (so recovery and `verify` can check at any sequence); per-block sums
   in segment headers at rollover and in snapshot headers. The checkpointer computes F in full over its
   private store and compares with the next segment's header; on a mismatch it doesn't publish, logs the
   blocks, keeps the segments as evidence, and repairs from the live state through the synchronous path.
   Recovery computes F in full and refuses to start on a mismatch, naming blocks (`--accept-replayed` as an
   explicit override). Migrations recompute F in full.
4. **Cost.** A few microseconds per commit (under 1% of a 2 ms write), 16 bytes per commit, 16 bytes of
   memory per stored entry (a few MB for the forum).
5. **First step.** Full `fingerprint(&Store)`, incremental maintenance, **in test builds an assertion after
   every commit that incremental equals full** (the most valuable part: catches forgotten state in every
   test of every app), values in frames and headers, comparisons in the checkpointer and recovery. Tests:
   injected replay faults (a dropped row, a misplaced order edit, a skipped counter, an unremoved pending
   run) caught by checkpointer and recovery naming the block, with repair; a test-only writer bypass trips
   the assertion; kill soaks and fixture replay unchanged; benchmark within noise. Unhappy with: an
   unstable hash, a fingerprint from change sets instead of live state, orders hashed in full per edit, a
   repair that discards evidence, no per-commit assertion in tests.
