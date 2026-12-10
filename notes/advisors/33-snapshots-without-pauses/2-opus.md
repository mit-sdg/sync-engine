# Round 33 · Opus 5.5 (condensed faithfully from its answer)

**Verdict:** build snapshots in the background from the log, not from the live state: a snapshot thread
loads the previous snapshot, replays the closed segments up to sequence S, checks every promise, and writes
`snap-S`. The writer never pauses (its only work is closing a segment); the code is the recovery path, the
most crash-tested there is; and every segment is re-loaded and re-checked while the server runs.

1. **Mechanism.** Replay closed segments in a background store (small code: the load path that stops at S
   already exists for `--until`; one extra copy of the state while it builds; no write pause): pick.
   Copy-on-write pages (`Arc<Page>`, `make_mut` after capture): medium code (every slot type shareable,
   including `Box<dyn Any>`, orders, singletons), one page per page written during the snapshot; second
   choice if a second copy is ever too much memory. A full clone at the barrier: a stopgap (tens of ms for
   the forum, growing). `fork`: unsafe with threads. Incremental snapshots: the log already is the
   differential.
2. **What is captured:** exactly what the log carries, through recovery's code: rows, identity counters,
   seq orders (whole vectors, rebuilt from order edits), singletons, pending and failed `after` runs,
   request-key records, the schema from segment headers; indexes rebuilt. With copy-on-write that list would
   become a hand-kept checklist, which is the risk replay avoids.
3. **The log.** Rollover stays on the writer at a group-commit boundary (sync, close, create the next
   segment with its header, sync the directory); triggers unchanged. The snapshot thread takes the newest
   closed segment's end S, loads `snap-P` plus segments to S into a private store, runs the full promise
   check, writes `.pending`, syncs, renames to `snap-S`, syncs the directory, applies today's retention. One
   build at a time; a late build skips to the newest closed segment. A crash mid-build: `.pending` ignored,
   recovery from the older snapshot and a longer log. Release rule and group commit unaffected. Memory: one
   extra copy while building (about 14 MB for the forum); optionally keep the private store between builds.
   A slow disk only delays snapshots; report the lag in sequences. A segment that doesn't load or a broken
   promise: stop the app loudly, as for a failed sync. The first snapshot after a migration or schema change
   stays synchronous, before serving.
4. **First step:** rollover on the writer; a checkpointer thread calling the existing load-until-S path and
   snapshot writer; remove the writer's snapshot barrier. Measure with 4 MB segments: write p99 and the
   longest stall in windows containing a snapshot (target: about one sync), peak RSS, build time, lag, one
   core and four. Tests: a replayed snapshot byte-equal to one encoded from live state at S (at every
   rollover of the 411-step fixture replay); kills at every step of a build; the soak with frequent
   rollovers; a corrupted closed segment stops the app with recovery's message; a slow disk delays snapshots,
   never writes. Unhappy with: a second encoder or loader beside recovery's, a snapshot containing a
   non-durable sequence, the writer waiting on snapshot I/O, `fork` or `unsafe`, copy-on-write before a
   measurement shows replay is a problem.
