# The store and transactions (first milestone)

Roadmap decision 8. **Decided with the lead designer on 2026-12-06** for the
first milestone: the state engine. Advice from GPT-6.2 Astra
(`../advisors/12-codegen/`).

## Decided

- **One writer at a time.** A flow's state changes run one after another, in
  memory, with an undo log: a flow that fails (a refusal, a fault, or a broken
  promise at commit) leaves no trace. Fast per flow, no retries. External
  input and output happen outside the transaction.
- **Parallel flows later, without changing concept code.** Actions are
  deterministic and replayable: the current time and randomness come from
  the transaction (`tx.now()`, `tx.random()`), and actions have no side
  effects. When measurements call for parallel writes, optimistic flows can
  replace the single writer. They must then check what each flow read,
  including lookups that found nothing and scans, not only what it wrote.
- **Concept code reads through views.** Rows are stored as structs, but
  `get(id)` returns a small read view with field getters, and writes are
  explicit setters. The engine can change how rows are stored, or start
  tracking reads, with no change to concept code. Concept code never holds a
  `&mut` row: stage changes, unique keys, and references must all be seen.
- **Identities** are 16 bytes: an origin (which concept instance and set
  allocated it, stable across renames and restores) and a number from that
  origin's counter, never reused. Origins are recorded durably when storage
  is persisted.
- **A flow is one transaction across concepts.** Each concept's code gets a
  view of the flow restricted to its own state.

## Engine details (no designer input needed)

- Iteration is deterministic within a run (so a flow can be replayed); sets
  are still unordered by contract, and tests shuffle them.
- Unique keys: an index per key, scoped as declared, on the stored values.
  During a flow, a lookup that finds two members (only possible in the
  middle of a swap) is a **fault** naming the constraint, which fails the
  flow; the lookup itself returns `Option`.
- Stages and plain subsets: membership indexes. `seq` order: spaced tags.
- The five promises are checked at commit, only for what the flow touched.
- A flow can reserve an identity before filling its row (for a row that
  refers to itself, or two rows that refer to each other); a reserved row
  must be filled before commit.
- Value types must be `Clone + Eq + Hash + Debug` (they are compared and
  indexed by their stored, normalized form), and **plain data**: nothing in
  them may change through a shared reference (no `Cell`, `RefCell`, or shared
  mutable pointers), or a read could change committed state behind the undo
  log and the indexes. Stable Rust cannot enforce this without copying every
  read, so it is a rule for the concept author, like `Eq` agreeing with
  `Hash` (decided 2026-12-06, after review). Wire encoding comes with the
  server.
- **Removing a member removes its own subset memberships** (and a
  singleton-subset role), for owned and parameter sets alike: they are the
  member's own data, like its stage fields. References to it from other rows
  are not cleaned up; they break Promise 1 at commit.
- A collection edit currently clones the whole row; fine for the first
  milestone, to revisit with storage.
- **No fault makes concept code produce a value** (decided 2026-12-07; see
  [Faults never reach concept code](../spec/02-actions-and-queries.md#faults-never-reach-concept-code)):
  `add` and `reserve` return the identity (on exhaustion, a recorded fault
  and an identity never issued); required singletons get their first values
  when the state is created, so reads return the value and there is no
  startup-only read.

## Storage and indexes for the first version (decided 2026-12-07)

The lead designer's bar: a reasonable first in-memory store, done well and
correct; no attempt to rebuild what databases do.

- **Rows in dense vectors.** An identity is an origin and a number from that
  origin's counter, so a table keeps its rows in a vector indexed by number
  (one vector per origin for a set keyed by outside identities). Lookups are
  array indexing; iteration stays deterministic (origin, then number).
- **Every field that holds an identity is indexed,** automatically, with no
  declaration in SSF: the reverse index the engine already keeps for its
  promise checks is exposed to concept code as generated lookups
  (`reviews.by_item(item)`), so the common queries ("reviews of this item",
  "tasks in this list") cost the number of matches, not the table. Unique
  keys and subset memberships stay indexed as today.
- **Not now:** indexes on plain values (ranges, sorting), query planning, or
  anything a measurement has not asked for. Commons' measured slow paths are
  the benchmarks.
- **Persistence, when it comes,** writes the committed changes down simply
  (an append-only log of committed flows, replayed at start, with an
  occasional snapshot); designed as its own piece.
- **Crates** (decided 2026-12-07): persistence is its own crate (it does
  file input and output, which stays out of the engine's core), and is the
  part expected to change (a file now, perhaps a database-backed log later).
  The in-memory store stays inside `engine` behind a clean `store` module
  boundary, not as a swappable backend: a real database would change reads
  (owned rows, input and output, perhaps async, pushed-down queries), so an
  interface designed now would not fit it. Concept code is shielded either
  way (read views and generated setters).

## Later

Persistence (above), the wire encoding of identities, and parallel flows.
