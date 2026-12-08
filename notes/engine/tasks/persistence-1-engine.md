# Task: persistence step 1, the engine side

Plan: `notes/engine/08-persistence.md` (approved; read it all). This step
gives the engine what persistence needs, with no files yet: an in-memory
journal proves it. Step 2 writes the files (`persistence` crate); step 3
serves the forum with a data directory.

The bar, as for the transport: **stable, minimal, very robust**; every
behavior tested; nothing panics; the core does no input or output.

## What to build

1. **Change sets.** At each successful commit, the store produces an owned
   change set for the flow: the new value of every row, singleton, and
   subset or stage membership it touched, the rows it removed, the identity
   counters it advanced, in declaration order, named by stable origin and
   field names (never vector positions). Built from what the undo log
   already knows; a failed or faulted flow has none. The `after` queue is
   store state, so its changes come for free; check that they do.
2. **Rows as `Value`.** Every concept state row and singleton encodes to and
   decodes from the wire `Value` by field name (generated with the concept
   modules); value types already implement `Wire`.
3. **Snapshots and loading.** Export the whole store as a snapshot (per
   origin: counter and rows; singletons; memberships) and build a fresh
   store from a snapshot plus change sets in order; indexes are rebuilt.
   After loading, a **full promise check** over the whole state (not only
   what a flow touched), with every violation listed.
4. **Schema descriptions.** The app's stored shape, by name: every set,
   field (type, optional or required, collection kind), subset, stage,
   singleton, unique key, and each value type's normalization version (an
   associated constant with a default of 1 that a value type bumps when its
   normalization changes). A compatibility check against a stored
   description: accepted are new concepts, sets, subsets, singletons, and
   optional fields, and renames declared as aliases (passed at start, the
   same way origin aliases are); refused with a precise message: a removed
   field or set, a new required field, a type or normalization change.
   (A unique key over existing duplicates is caught by the full promise
   check.)
5. **The `Journal` trait** in the engine: the app hands each committed
   flow's change set to its journal, which returns only once the change is
   durable; at start the app loads its state from the journal. If the
   journal fails, the app is **stopped**: that flow and every later call
   answer a fault, and `Served` reports it so a host can exit (the
   in-memory state then holds a commit that is not durable and must not be
   served). `App::start` takes an optional journal; without one, behavior is
   exactly today's. A brand-new store records its creation and its first
   startup flow as the first change set; a restart loads, then runs the
   startup flow as usual (its reactions must be idempotent; record its
   changes).
6. **An in-memory journal** for tests.
7. **The strict JSON codec moves** from `transport-http` into the engine's
   wire module (bytes to `Value` and back, with the same rules), shared by
   the transport and, next, by persistence. The transport keeps working
   unchanged.

## Tests

- **Replay equality on the forum:** run commons' 411-step in-process replay
  with an in-memory journal, and after every step rebuild a store from the
  journal and compare its snapshot with the live one's (counters, subsets,
  pending `after` runs included). Also restart from the journal at random
  steps and check the answers match an uninterrupted run.
- Change sets for each kind of write (insert, update, remove, subset and
  stage moves, singletons, counters past a removed highest member, `after`
  runs queued and finished); a failed flow records nothing.
- The full promise check catches a broken state on load.
- Every accepted and refused schema change, with its message.
- A journal failure stops the app (later calls fault; `Served` says so).

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
dependencies. Don't commit, push, or edit `notes/`. Workspace tests, clippy
with `-D warnings`, `fmt --check`, docs; the forum replay still 410/411 (in
process and over HTTP).

## Report back

The change set, snapshot, schema description, and `Journal` types as
written; a change set from a forum flow printed as JSON; line counts;
judgment calls.
