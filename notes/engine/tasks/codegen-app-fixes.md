# Task: generating the app, fixes and round 23

Follows `codegen-app.md` (merged as b92f863). Three sources: the decisions
of advisor round 23, an independent review (Astra; its reproductions are in
`/mnt/dev-temporary/sync-engine/scratch/review-codegen-app/codex-independent-1698699/`:
turn each into a test), and the forum's generated app, which is now built
(`example-apps/forum`, `build_app`) and is the large real test of the
generator. A second review (Opus) may add items later.

## 1. Round 23 decisions (in the notes)

- **Identity singletons** (`notes/spec/02-actions-and-queries.md`, "Faults
  never reach concept code"): a required singleton holding an identity has
  no `Initial` field; its `get()` is total (unset: a recorded fault naming
  the singleton, "not yet set by startup", and an identity never issued);
  `is_set()` only for these; the startup flow's commit check fails startup
  if it is unset. Update the forum's Hosting: no `install`, no field in the
  struct; `ensureForum` uses `is_set()`.
- **Text into identities** (`notes/engine/06-running-compositions.md`,
  under "Wire"): a computation whose outputs hold identities receives
  `&WireCx` from the generated code. Concepts never hold a `WireCx`; change
  the forum's Linking to `setLinks(Source, targets)` only and Authenticating
  to drop the identity branch of `resolveIdentity`, and give the forum the
  computations and composition lines that replace them (dropping targets
  that are not current members), so its compositions still check with no
  diagnostics.
- **Calling concepts without reactions** (same note, its own section):
  `app.without_reactions(now, seed, |d| …)`; split each per-instance action
  function into the checked call and the dispatch of its reactions.

## 2. Review findings (correctness; each gets a test)

1. **Returned members are not checked.** An action or query answering an
   identity of the concept's own set that is not a member must fault at the
   call boundary, before `after` runs are recorded or reactions dispatched
   (optional, many-row, and several-column results too). The language now
   relies on this.
2. **Generated locals capture composition names** (`items` in a
   comprehension; `let a = number` in `number in a`). One collision-free
   allocator for every generated name.
3. **An optional input passed to a total one-column view** generates code
   that does not compile (`Option<Body>` where `Body` is needed). One owner
   for a call result's presence.
4. **A true/false view drops the reads of its `order by`**, hiding a
   `NotFound`. Skip sorting, keep the reads.
5. **`set of` inputs lose set meaning** (duplicates counted, order compared).
   Decode and compare by the declared collection kind.
6. **The debug sibling check misses singleton assignments** of an equal
   value; attribute them as table writes are.
7. **A failed `after` run is reported before it is archived.** Publish the
   outcome after the archive commits. (Restoring pending runs after a
   restart belongs to persistence, later; not here.)
8. **Clippy fails on the forum's generated app:** a discarded unit block
   around `Hosting.ensureForum` (`unnecessary_operation`) and `let _arg_5 =
   _arg_5` in `theInboxOf` (`redundant_locals`).

## 3. Shorter, plainer, faster generated code

The generated code should read like code a person would write. Measure the
Blog snapshot and the forum's `app.rs` before and after.

- Moves, copies, and borrows by use instead of `owned(&x)` (193 in Blog);
  no `_arg_N` unless evaluation order or a borrow needs it; compare
  directly (`status == Some(Draft)`), not through `match (a, b)`.
- A reaction's case struct holds only what its `then` reads; work that does
  not depend on the case is done once.
- One shared adapter for the registry's reply conversion; build `Cx` once
  per entry point.
- Views read without a write flow: an engine entry point that gives a flow's
  time and reads, without the journal and commit.
- The `after` queue drains in order without shifting (front removal).
- Narrow the module-wide `#[allow(…)]` to what generated code truly needs.

## Rules and done means

Follow `AGENTS.md`. No new dependencies outside test code. Don't commit,
push, or edit `notes/`. Workspace tests, clippy with `-D warnings` (the
forum's generated app included), `fmt --check`, and docs pass; snapshots
regenerated and reviewed.

## Report back

Each item: the change and its test; line counts of the generator and of
the Blog and forum generated apps, before and after; judgment calls.
