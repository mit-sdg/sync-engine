# Advisory round 26: persistence

You are one of three independent advisors on a Rust engine for concept design (the
"sync-engine"). Answer from this brief alone; it holds everything you need. Answer only; do not
read files, run commands, or edit anything.

## Where things stand

- An app is concepts (each with its own state: sets of members with fields, subsets, singletons)
  connected by compositions. The build generates Rust: each concept's state tables and an `App`
  with one method per request. Identities are 16 bytes: an **origin** (which concept instance and
  set allocated it, with a stable name such as `Posting.Posts`, kept as an alias across renames)
  and a number from that origin's counter, never reused.
- **The store** (crate `engine`) keeps everything in memory: rows in dense vectors by identity
  number, indexes for unique keys, identity fields, stages, and subsets. **One writer**: flows run
  one at a time; a flow's changes go to an undo log; at commit the engine checks the state's
  promises (only for what the flow touched); a failed flow leaves no trace. Flows are
  deterministic given their inputs, the time `now`, and a `seed`; secure randomness (session
  tokens) comes from a separate entropy source.
- **The HTTP transport** is done: one writer thread owns the `App`; a request commits, its answer
  is sent, then pending `after` runs (deferred reactions, stored as app state in the store) run
  as their own flows. A dead writer stops the server so a supervisor restarts it.
- **Decided earlier:** "Persistence writes the committed changes down simply (an append-only log
  of committed flows, replayed at start, with an occasional snapshot); designed as its own
  piece." It is **its own crate** (a file now, perhaps a database-backed log later); the store
  stays in `engine`. The core does no I/O. When state is saved, creating the state and its first
  startup flow commit together. Required singletons get initial values when the state is
  created; identity singletons are set by the startup flow.
- **Open questions recorded:** schema migrations (a field added to an existing set, a unique
  key added over existing duplicates, a value type's normalization changed); pending and failed
  `after` runs across a restart, and how a deferred run's payload version changes when its
  trigger's fields are renamed; rolling deploys (two processes running startup flows against the
  same data).
- **Priorities:** it must build and be correct; then performance; then minimal, clean, readable
  code; few dependencies, each with a reason. The lead designer's bar for the transport was
  "stable, minimal, very robust", and holds here: no committed write may be lost or half-applied,
  and a crash at any moment must leave data that loads.
- **Scale:** the first user is a course forum (hundreds of students, thousands of posts per
  term); one machine, one process; the state fits in memory comfortably.

## The questions

1. **What the log records.** (A) **Changes**: per committed flow, the row-level changes (inserted,
   updated, removed rows and singletons, counters advanced); replay applies them. (B)
   **Commands**: per flow, its inputs (the request and its input, `now`, `seed`, the entropy it
   drew); replay re-runs the code. (C) Both. Consider code changes between runs, determinism,
   size, and the speed of starting.
2. **Durability.** When is a write durable, and when does the client get its answer: after an
   `fsync` per flow; after a group commit (the writer batches flows, one `fsync`, then answers
   all); or asynchronously (answer first, write soon, accept losing the last moments on a
   crash)? The single writer may matter here.
3. **Format.** How records and snapshots are encoded: the engine's existing wire encoding
   (`Value`: JSON-like, with stable origin names), a compact binary format (which?), or another
   crate's format; checksums and torn-write handling; how a snapshot is taken without stopping the
   writer for long (or whether a short stop is fine at this scale); when the log is truncated.
4. **Starting.** Load the latest snapshot, replay the log after it, check the promises; what
   happens on a corrupt or torn tail, on a snapshot from a different code version, on a log that
   does not load.
5. **Changes to the app between runs (schema migrations).** What the first version supports:
   refuse to start on any change in stored shape; accept additive changes (a new set, a new
   optional field, a new concept) with defaults and refuse the rest; or declared migrations
   (Rust functions, or a small migration file) run at start. How a renamed set or field is
   handled (the identity origin already keeps aliases). What happens to pending `after` runs whose
   payload shape changed.
6. **One process at a time.** How to make sure two processes never write the same data (a lock
   file; something else), and what that means for deploys.
7. **Backups and inspection.** How an operator backs up and restores, and whether there is a
   way to read the data (a dump to JSON, a small command) without starting the app.
8. **The crate boundary.** What the engine exposes to the persistence crate (for example a
   change set per committed flow, and a way to load a snapshot into a fresh store), and what the
   persistence crate's public surface is. Where faults and traces go (kept or not).
9. **Tests that would convince you** the data survives anything: crash points, torn writes,
   replay equals the original state, large logs, start-up time, fsync cost.

## What we ask

For each question: your pick (or a better option), why, and the main risk. Keep the priorities
and the scale in mind (one process, a course forum; data fits in memory; few dependencies).
Then one line: anything you would decide differently from every option given.
