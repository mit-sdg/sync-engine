# Round 33: snapshots that don't stop writes

Answer only, no edits. You may read the repository at /home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon
(branch rust-engine). Background: `notes/engine/08-persistence.md` (snapshots, "Measured", "Order edits"),
`crates/persistence/FORMAT.md`, `notes/engine/09-group-commit-and-parallel-reads.md` (the writer, the
reader-writer lock over the app, the release rule, snapshots at a barrier), `notes/engine/tasks/paged-tables.md`
(table storage moving to fixed-size pages, being built now), and `crates/engine/src/table/`.

## Where we are

State lives in memory; every commit appends its change set to a log segment. A snapshot is written once per
64 MB of log or once a day, synchronously between flows, through the same crash-tested path as everything
else: the writer stops, encodes the whole state, writes and syncs it, and continues. Measured: 124 ms for a
million-row store (release build), and about 1 s for a 14 MB forum snapshot under load (before order edits
shrank change sets). Reads run in parallel under a reader-writer lock, but the snapshot holds the writer, so
every write waits, and the pause shows up in write latency every time a segment fills. Tables are moving to
fixed-size pages of 1,024 slots (allocated on first write, freed when empty).

## The question

How should the engine take a snapshot without stopping writes for longer than a small constant, while
keeping a snapshot exactly the state at one committed sequence and keeping recovery as simple and as
crash-tested as it is now?

## Please answer

1. **The mechanism:** copy-on-write pages shared between the writer and a snapshot thread (capture page
   pointers at a sequence, copy a shared page before writing it), a full clone of the state, a fork-like
   approach, incremental or differential snapshots, or something else? What does each cost in code, memory,
   and write latency, and which fits this engine?
2. **What else must be captured at that sequence** (identity counters, seq orders, indexes or only the rows
   they are rebuilt from, singletons, pending `after` runs, request-key records, the schema), and how
   seq orders (vectors today) fit the mechanism.
3. **Interaction with the log:** when a segment is retired, how a crash during a background snapshot
   recovers, how the snapshot's sequence relates to group commit and the release rule, and memory limits
   (a slow disk while writes continue).
4. **The smallest first step,** the measurements that would show it worked (write p99 and the longest pause
   during a snapshot, memory overhead), the tests that would convince you, and what would make you unhappy.
