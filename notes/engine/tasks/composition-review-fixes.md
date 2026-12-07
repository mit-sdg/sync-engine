# Task: the `composition` crate, review fixes and simplification

Two fresh reviewers (Astra, Sol) reviewed the whole crate at bc4f390; their
answers are in `/mnt/dev-temporary/sync-engine/scratch/review-composition/answers/`
with every reproduction written out. Each fix gets a regression test (the
reproduction, through `composition::read` and `composition::check`).
Checking the forum takes 20–30 ms; no performance work.

## Correctness

1. **Membership is decided before the writes are known.** A test made in a
   reaction's `where` is used in its `then` after an earlier sibling could
   remove the member (no `ConditionNotFound`, no fault in the flow tree);
   an earlier list element's action leaves a later element's proof standing
   (`[Probing.add(…).entry is entry, Probing.isKnown(entry)]`); and the
   converse, a proof dropped across a write to an unrelated concept
   (`Pairing.pair` before `Probing.isKnown`). Keep each call site's
   generated errors until the analysis knows which membership facts hold
   when the call runs, and decide once, from the real write footprints, for
   warnings, reply errors, and the tree. One rule for ordered evaluation
   (arguments, lists, comparisons, `and`/`or` short-circuit): a later part
   sees the earlier parts' writes.
2. **Invalid built-in values and aggregates pass:** `size: Count = "many"`,
   `Count = -1`, `sum([true, false])`, `sum(["x"])` (the last breaks the
   generated Rust). Reject them at the source location.
3. **A computation header continued onto a `: (…)` line is rejected**
   (allowed by section 2 for views and computations); **`snake_case` names
   are accepted** (`request wrong_name()`). Both in the grammar and layout.
4. **The order analysis misses writes carried into the next loop
   iteration** (a body's reaction writes what the next iteration reads):
   feed the body's possible writes back into the body; the list and its
   filter stay in the one-time selection.
5. **A view that ignores an input still blames it:** `firstEntry(left,
   right)` answering `left` lists `right reaches Pairing.pair`. Views with
   a checked body record which inputs supply each output field (opaque
   computations keep the conservative rule).
6. **The flow tree puts a nested call's handler under the next call**
   (`known = Probing.isKnown(entry: Probing.add(…).entry)` with `on
   Rejected: known = false`): place it at the call it catches.
7. **Cascades:** one misspelled call (`Probing.tuoch`, `Probing.remvoe`,
   `Probing.isKnwon`) also yields `UnknownName`, `HandlerCall`, or
   `CannotInfer` for things that only depend on resolving it. Keep the
   unresolved call's written names and suppress what depends on it;
   independent errors in one file still all show, in source order (header
   errors included).

## Simpler (after the fixes)

1. **One record per call site** of what it can do (actions it calls,
   errors it can raise, membership checks), used by handlers, request
   summaries, flow analysis, and the tree, in place of `Invocation`,
   `CallEvent`, and `Effect` copies.
2. **Shared ordered evaluation and boolean-branch traversal** between the
   checker's environment and the identity analysis (each keeps its own
   facts).
3. **Each written declaration paired with its resolved header** in one
   enum (no fabricated fallback header); type finalization reuses shared
   child traversal.
4. **Location-free leaf enums** (`Comparison`, `PresenceTest`, row counts)
   shared between the written and checked models; aggregates as an
   expression with one operand, not a synthetic call signature (this
   touches codegen; keep the generated app's behavior).

## Rules and done means

Follow `AGENTS.md`. No new dependencies. Don't commit or edit `notes/`.
Stay in `crates/composition`, `fixtures/compositions`, and what codegen
needs for item 4 of "Simpler". Workspace tests, clippy with `-D warnings`,
`fmt --check`, docs; the forum still checks with no diagnostics and its
replay is still 410/411; snapshots regenerated and reviewed (report any
change in `Forum.flow`).

## Report back

Each item: the change and its test; source line counts by module before
and after.
