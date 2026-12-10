# Round 34: a fingerprint of the live state

Answer only, no edits. You may read the repository at /home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon
(branch rust-engine). Background: `notes/engine/08-persistence.md`, `crates/persistence/FORMAT.md`,
`notes/engine/13-background-snapshots.md` (especially "After the review"), `notes/engine/09-group-commit-and-parallel-reads.md`,
and `crates/engine/src/table/` (paged rows).

## Where we are

State lives in memory. Every commit journals its change set (after-images of rows, identity counters,
seq order edits, pending `after` runs, request-key records). Snapshots are now built in the background:
a checkpointer replays the previous snapshot and the closed segments through recovery's own loader,
runs the full promise check, and publishes `snap-S`. Start-up recovery uses the same loader.

Nothing checks that what replay builds equals what the live writer had. A replay bug that silently
drops or alters a row (one that breaks no promise) would produce a snapshot, and a recovered store,
that differs from the state every answer was computed from, and nobody would know. Today only tests
compare a built snapshot with one encoded from the live state, at every rollover of the forum's fixture
replay.

## The question

Should the engine keep a fingerprint of its state that the live writer maintains and replay
reproduces, so a background build and a start-up recovery can each prove they reached the same state
the writer had at sequence S? If so, how, at what cost per commit?

## Please answer

1. **Is it worth it?** Weigh the failure it catches against the code and per-commit cost, given that
   recovery is already the most-tested path.
2. **The mechanism:** an order-independent hash over rows updated incrementally at commit (the old row's
   contribution out, the new one's in; where the old contribution comes from), a hash chain over change
   sets (which checks the log, not the replay), a periodic full recomputation off the writer, or
   something else. What exactly it covers (rows, subset membership, seq orders, counters, singletons,
   pending runs, request-key records) and in what canonical form.
3. **Where it lives:** recorded in each commit, at rollover boundaries, or in snapshot headers; how
   the checkpointer and recovery compare it; what happens on a mismatch (stop, repair from the live
   state, refuse to start).
4. **Cost:** CPU per commit on the forum benchmark, journal bytes, and memory.
5. **The smallest first step,** the tests that would convince you (including one that deliberately
   breaks replay), and what would make you unhappy.
