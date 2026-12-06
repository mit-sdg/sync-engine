# Task: code generation step 2, the store and the accessors

Read first: `notes/engine/04-codegen.md` (what is generated, decided),
`notes/engine/05-store.md` (the store and transactions, decided),
`notes/ssf/12-promises.md` (the five promises checked at commit),
`notes/ssf/06-singletons.md` (startup, `try_get`), `07-uniqueness.md`
(lookups, faults), `09-sequences.md`, `10-set-field-fields.md`, and
`AGENTS.md`. Step 1 is merged: `crates/codegen` generates the types,
`crates/engine` holds `Ref`, `crates/examples-app` compiles the eleven
examples.

Work in the worktree given in the message that sent you here, on its branch.
Another worker is changing `crates/spec/` at the same time: do not change
anything there; use only its public API.

## Goal

A concept's code can run flows against an in-memory store through generated,
typed accessors, and every flow either commits with all five promises kept or
leaves no trace. This is the core of the first milestone (the state engine).

## The engine (`crates/engine`)

- **Identities:** `Ref` (origin + number, private); allocation per origin,
  numbers never reused.
- **A flow** (`engine::Flow` or similar): one transaction, one writer at a
  time; holds the undo log, the flow's instant (`now`), seeded randomness,
  and any fault. Commit runs the promise checks; a refusal, a fault, or a
  broken promise rolls everything back. No panics: faults are values.
- **Building blocks the generated code uses** (names are yours): rows of a set
  keyed by identity, with deterministic iteration; unique indexes that allow
  two entries for one key during a flow (a lookup that sees two records a
  fault naming the constraint and returns one of them); membership indexes for
  stages and plain subsets; ordered tags for `seq`; a cell for a singleton.
  Each records its own undo entries.
- **Startup:** a startup flow in which plain singletons may be absent
  (`try_get`); after startup commits, every plain singleton exists (promise 2).
- Keep it small and plain. No traits unless they remove real duplication.

## The generated accessors (`crates/codegen`)

For each concept, in addition to step 1's types: a `State` (built from the
engine's blocks), and a facade `Tx<'_>` over (`&mut State`, the flow), since
an app cannot add inherent methods to the engine's own types. Per
`04-codegen.md`'s table and `05-store.md`:

- owned sets: `add(Post) -> PostId`, `reserve() -> PostId` + `fill`, `get(id)
  -> Option<PostView<'_>>` (field getters, no `&Post`), one setter per field,
  `set_status(id, PostStatus)` for the stage, `remove`, iteration of ids;
- parameter sets with fields: `set(user, UserFields)`, `get`, `remove` (local
  fields only);
- singletons: `get()` (a fault if missing after startup), `set`, `try_get()`
  (startup only, else a fault), `clear()` for optional ones;
- singleton subsets, plain subsets (membership with their fields), stages
  (iteration of a stage's members), set fields and pairs
  (`recipe_ingredients(bread).set(flour, …)`), seq fields and top-level seqs
  (`append`, `move_before`, `remove`, ordered iteration);
- one lookup per unique key, scoped, returning `Option`;
- `tx.now()` and `tx.random()`.

**Promises at commit** (generated per concept, only for what the flow
touched): every member a field mentions is in its set (1); required fields
and stage fields present, plain singletons exist (2); a subset-typed field
holds a subset member (3); containment (4); uniqueness (5). A broken promise
names the declaration and the members.

## Also fix (final review of `codegen`)

- **Stale outputs:** `codegen::build` removes generated files for concepts
  that no longer exist (only files it wrote: track them, for example with a
  manifest in the output directory); test two successive builds.
- **Rust keywords:** every field or type name that is a Rust keyword,
  including reserved ones (`abstract`, `final`, `override`, …), is emitted
  raw (`r#abstract`); test the full keyword list.
- **File name and concept name:** at the file boundary (in `codegen`, not in
  `spec`), a file's stem must equal its concept's name (`Billing.concept`
  holding `concept Shipping` is an error).

## Tests (in `crates/examples-app`)

Turn three example concepts' principles into tests, written as plain action
functions against the generated accessors:

- **Publishing:** publishing sets `published_at`; archiving drops it; a post
  cannot be Published without the time (a compile-time fact: show it in a
  doc comment, not a test).
- **Flagging:** a second open flag on the same target by the same reporter
  breaks uniqueness at commit and rolls back; dismissing then flagging again
  works.
- **Sessioning:** startup sets `Limits`; a session's token is found by its
  unique lookup; ending removes it.

And engine tests: rollback leaves no trace (rows, indexes, counters within
the flow); a reserved identity left unfilled fails the commit; a lookup that
sees two members mid-swap faults; promise 1 and 3 failures name the member.

## Rules of the road

Follow `AGENTS.md`. No new dependencies unless justified in `Cargo.toml`. No
threads. No `unwrap`, `expect`, or `panic` in library code. Deterministic
output. Use `~/.cargo/bin/cargo`. Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, and
`fmt --check` pass with no warnings.

## Report back

Files added and changed, line counts per crate, the generated accessor code
for one concept (an excerpt), how promises are checked, and the questions you
had to decide yourself.
