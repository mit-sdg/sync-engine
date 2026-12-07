# Task: a value type cannot take a name the concept already uses

Decided 2026-12-07: `notes/ssf/02-value-types.md` ("A value type cannot take
a name the concept already uses"), `notes/ssf/05-classifications.md` ("A
value's name is not a type"), and the new bullet in step 1 of
`notes/engine/02-checking.md` ("A value type taking a used name"). Read
those, `AGENTS.md`, and `notes/engine/03-recovery.md` ("Priority").

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/spec` and `concepts/bad/`.

## What to build

1. **One error kind** (replacing the `ValueTypeIsSetName` warning) for a new
   value type, in state or in a signature, whose name is:
   - a classification value of the concept (`submit (Draft)`, `a Draft`);
   - a subset's qualifier (`promote (Featured)` beside `a set of Featured
     Items`);
   - a set's name, including a parameter's implicit set (`remove (Items)`,
     `pick (chosen: set of Items)`, `a pinned set of Notes`).
   Every position where a word becomes a value type is covered, by one check
   at the place value types are registered, not one per position.
2. **The hint names the intended type:** for a set's name, its member type
   ("write `Item`"); for a value or qualifier, the member type of the set it
   belongs to, and in a signature "take `Item` and refuse when …". When the
   intended type is clear (exactly one set), the part keeps it; otherwise it
   is left unresolved. Either way the word is not added to `value_types`.
3. **Messages** in `report/messages`, in the existing style.

## Tests

- `concepts/bad/`: one line per case (a value, a qualifier, a set's name in
  state, a set's name in a signature, a parameter's implicit set); update
  the snapshots that held the old warning.
- The eleven examples still read with no diagnostics.

## Rules of the road

Follow `AGENTS.md` (few, short comments). No new dependencies. No `unwrap`,
`expect`, or `panic` in library code. Use `~/.cargo/bin/cargo`. Do not commit,
push, or edit `notes/`. Scratch under `/tmp/`, deleted when done.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D warnings`,
and `fmt --check` pass with no warnings; snapshots regenerated and the diff
reviewed.

## Report back

Line counts of `crates/spec/src` before and after; the new kind and its
messages; the snapshot diff; judgment calls.
