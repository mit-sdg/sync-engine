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

## Later

Persistence (a log or snapshots), the wire encoding of identities, and
parallel flows.
