# Task: generate the Actions and Queries traits

Decided: `notes/spec/02-actions-and-queries.md` ("Generated Rust" is the
specification of this task). The `spec` crate now gives checked
`Schema::actions` and `Schema::queries`. Also read `AGENTS.md`,
`notes/engine/04-codegen.md`, `crates/codegen/README.md`, and print a
generated module (`cargo run -p codegen -- concepts/examples/Publishing.concept`).

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/codegen`, `crates/engine` (only for
`ReadTx`), `crates/examples-app`, their READMEs, and the snapshots; not
`crates/spec`.

## What to generate, per concept

- `pub trait Actions` with one method per action:
  `fn publish(&self, tx: &mut Tx<'_>, item: Item) -> Result<values::Time, PublishRefusal>`.
  Inputs are plain parameters (named by the specification's names, in
  snake_case). No refusals: return the output directly (`()` when none). One
  output: the value itself. Several: a generated `<Action>Output` struct.
- `pub enum <Action>Refusal` with one variant per code, in declaration order.
- `pub trait Queries` with one method per query, taking `&ReadTx<'_>`:
  one → `T` or `<Query>Row`; optional → `Option<…>`; many → `Vec<…>`. One
  column is the value itself; several are a `<Query>Row` struct.
- `ReadTx<'_>`: a read-only view of the concept's state (the read accessors
  only: views, iteration, lookups; no setters, no `add`, no `remove`), so a
  query cannot write. Get it from the flow or the store in a way that cannot
  change state.
- Types: member types and parameters are the identity types; value types are
  `values::X`; classification types are the plain value enum (`Status`);
  `optional X` is `Option<X>`; `set of X` and `seq of X` are `Vec<X>`.
- Generated names never clash with state names (suffixes as above); names
  from the specification keep their meaning (the field names of outputs and
  rows are the specification's part names).
- A short doc comment per action and query from its first prose line, and on
  each refusal variant from its `when` text (few, short comments).

## The example app

Implement `Actions` and `Queries` for Publishing, Flagging, and Sessioning in
`examples-app` (replacing today's free action functions), and run their
principle tests through the trait methods. The other eight examples must
still compile (their traits are generated; they need no implementation).

## Tests

- Snapshots of the generated code for all examples (regenerate and review).
- A compile-fail doc test: an implementation that returns an undeclared
  refusal, or misses an action, does not compile.
- A test that a query cannot write (a compile-fail doc test is enough).

## Rules of the road

Follow `AGENTS.md` (few, short comments). No new dependencies. No `unwrap`,
`expect`, or `panic` in library code. Use `~/.cargo/bin/cargo`. Do not commit,
push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, `fmt --check`,
and `cargo doc --workspace --no-deps` pass with no warnings.

## Report back

Line counts (codegen, engine, snapshots) before and after; the generated
Publishing traits and refusal enums in full; the Publishing implementation in
`examples-app`; judgment calls.
