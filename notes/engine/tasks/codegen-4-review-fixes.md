# Task: fixes and simplification from the codegen and engine review

Two fresh reviewers (Opus 5.5 and GPT-6.2 Astra) read `codegen`, `engine`,
and the generated code at `e5707fc`. Reviews:
`notes/advisors/14-codegen-engine-review/1-responses.md`. Read `AGENTS.md`,
`notes/engine/04-codegen.md`, `notes/engine/05-store.md`, then the reviews.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/codegen`, `crates/engine`,
`crates/examples-app`, their READMEs, and the generated snapshots; not
`crates/spec`.

## Decided

- **Value types are plain data** (Astra 1). A value type must not change
  through a shared reference (no `Cell`, `RefCell`, or shared mutable
  pointers), just as its `Eq` and `Hash` must agree. Stable Rust cannot
  enforce it without copying every read, so it is a written rule: state it in
  one line in the engine's and codegen's READMEs and in the doc comment where
  value types are required. Keep Astra's input as an ignored or documented
  case, not a fix.
- **Removing a member removes its own subset memberships** (Opus 2), for owned
  sets and parameter sets alike: subset membership and a singleton-subset
  role are the member's own data, like its stage fields. References to it from
  other rows are not cleaned up; they break Promise 1 at commit. Decide
  "base set" from the table's declared kind, not from whether it has an
  origin.

## Bugs

1. **Collection writes that do nothing** (Opus 1): when the owner is missing
   or not in the stage that holds the field, fault with `MissingMember`, like
   field setters. Each returned `bool` has one meaning (inserted, or
   removed); mark them `#[must_use]`.
2. **Nested stage bindings collide** (Astra 2): allocate generated local names
   against every enclosing binding; test the lookup and the commit for
   Astra's two-level input.
3. **Concept code can make up identities** (Astra 3): `User(p.0)` must not
   compile in concept code. Keep identity fields private to the generated
   code; give compositions and tests one clearly named way to bind an outside
   identity (for example `Item::bind(engine::Ref)`), and add a compile-fail
   case (a doc test with `compile_fail` is enough).
4. **Name captures** (Astra 4): concepts with sets or parameters named
   `Option`, `Output`, `Flow`, `State`, `Tx`, `Store`, or fields named `flow`,
   `id`, `row`, `value`, `facts` must generate code that compiles. Keep
   generator-private names out of the concept's namespace and refer to std
   types in a way a concept name cannot shadow. Add a fixture concept with
   these names to `examples-app` so it is compiled, not text-matched.
5. **A required singleton's projection skips its fault** (Astra 5): opening a
   projection on a missing required owner faults like `get`.
6. **Minimum Rust version** (Astra 6): use `fetch_update` (or anything
   available in 1.88) instead of `AtomicU64::try_update`.
7. **Deterministic fault text** (Opus 3): origins are numbered per store, not
   per process; a fault names members as `Sessions#3`, once each.

## Readability of the generated code

8. Generated code is shaped like `rustfmt` output (no line over about 100
   characters). One naming scheme for accessor types (`SessionsTx`,
   `LimitsTx`, `OrderLinesTx`). No empty structs, empty collector functions,
   unused-but-underscored locals, or misleading names (Opus 4). Views built
   with `.map(SessionView)` (Astra 7).
9. `tx.now()` returns the engine's time type, not a bare `u64`.
10. A parameter `seq` has one way to add (no `append` and `set` that do the
    same thing).

## Less code

11. **Codegen:** compute each block's kind once (`OwnedSet`, `ParameterSet`,
    `ImplicitSet`, `Singleton`, `Subset`, `SingletonSubset`, `Stage { owner,
    field, variant }`, `Pair`) and match on it, replacing the scattered
    predicates and the repeated stage resolution (Opus 6, Astra 7). Delete the
    text-searching "is this name used" heuristics; bind with `{ field, .. }`
    or allow unused variables on generated collectors (Opus 5). Keep the
    stale-output manifest (it stops an app from compiling against a deleted
    concept).
12. **Engine:** field sequences as a `Vec` (Astra 8); pairs as a plain
    ordered list or key-to-element map, with the element's key carried in the
    fact so a lookup returns the element directly (Opus 7); check the store
    once in `tx`, not in every block (Opus 8).
13. Record in `05-store.md`'s spirit, as a one-line comment where it happens:
    a collection edit clones the row (fine for now). (Do not edit `notes/`; a
    code comment is enough.)

## Tests

14. Add: containment entered from the subject side; Promise 1 for a parameter
    set with fields (vouching for a user with no reputation); removing a
    parameter-set member that is in a subset; a collection write outside its
    stage; a panic inside an action, then reusing the store. Remove the
    overlap between the Publishing principle test and
    `published_rows_carry_their_stage_fields`.

## Rules of the road

Follow `AGENTS.md` (guideline 8: few, short comments). No new dependencies.
No threads. No `unsafe`. No `unwrap`, `expect`, or `panic` in library code.
Use `~/.cargo/bin/cargo`. Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, `fmt --check`,
and `cargo doc --workspace --no-deps` pass with no warnings; snapshots
regenerated and reviewed.

## Report back

Line counts (codegen, engine, snapshots) before (about 2,530, 1,910, 1,179)
and after; the generated Sessioning module in full; judgment calls.
