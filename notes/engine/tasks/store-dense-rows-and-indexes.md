# Task: dense row storage and identity-field lookups

Decided: `notes/engine/05-store.md`, "Storage and indexes for the first
version". Read it, `AGENTS.md`, `crates/engine/README.md`, and
`crates/codegen/README.md`; print a generated module
(`cargo run -p codegen -- concepts/examples/Reviewing.concept`).

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/engine`, `crates/codegen`, `crates/examples`,
their READMEs, and the snapshots.

## What to build

1. **Dense rows.** A table stores its rows in a vector indexed by the
   identity's number; a set keyed by outside identities (a parameter's set)
   keeps one vector per origin. Reserved and removed slots, undo, and
   deterministic iteration (origin, then number) behave exactly as today.
2. **Lookups by identity fields.** For every field whose type is a member
   type or a parameter (including collection fields of identities and stage
   fields), generate a read-only lookup on the table's handle, on both `Tx`
   and `ReadTx`: `reviews.by_item(item)`, returning the members whose field
   holds that identity, in deterministic order. Back it with the reverse
   index the engine already maintains for promise checks (extend it where a
   field kind is not yet covered). Name lookups so they never clash with
   other generated names.
3. **Use them** in the example concepts' implementations where a query now
   scans a table (for example, reviews of an item).
4. **A small benchmark** (a test or example binary, no new dependency) that
   adds many rows and runs lookups and flows, printing timings before and
   after, so later work has a baseline.

## Correctness first

Tests: lookups see a flow's own uncommitted writes and forget them after a
rollback; removing a member or changing a field updates the lookup;
collection fields of identities are indexed per element; the promise checks
and all existing tests behave exactly as before.

## Rules

Follow `AGENTS.md` (few, short comments; no `unwrap`, `expect`, or `panic`
in library code; no `unsafe`; no new dependencies). Do not commit, push, or
edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D
warnings`, `fmt --check`, `cargo doc --workspace --no-deps` pass with no
warnings; snapshots regenerated and reviewed.

## Report back

The new storage layout, the generated lookup API (with one example), the
benchmark numbers before and after, line counts, and judgment calls.
