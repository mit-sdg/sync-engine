# Task: read and check actions and queries in `spec`

Decided: `notes/spec/02-actions-and-queries.md` (read it closely; it is the
specification of this task). Also read `AGENTS.md`,
`notes/spec/01-concept-file.md`, `notes/engine/03-recovery.md` ("Priority":
every mistake gets a message; extra messages after a mistake are fine; clean
code first), and `crates/spec/README.md`.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/spec`, `concepts/`, and the `spec` README; the
other crates only if they stop compiling because `written.rs` or
`schema.rs` changed (keep that to the minimum; code generation for actions is
a separate task).

## What to build

1. **What was written** (`written.rs`): today `actions` and `queries` are raw
   `Text`. Replace them with structured, positioned data: each action (name,
   inputs, outputs, refusals with their code and optional `when` text, prose)
   and each query (name, inputs, shape: one, optional, or many, outputs,
   prose). A part is an optional name plus its type (a type name, `optional
   X`, `set of X`, `seq of X`). Keep "what was written" separate from the
   checked schema.
2. **The grammar** (`core/concept.pest`, `core/grammar.rs`): signature lines,
   `refuses Code when …` lines (`when …` optional), and prose lines under a
   signature. A line under a signature that starts with `where` is an error
   (reserved). Comments follow the existing rule for parsed sections.
3. **Layout:** the actions and queries sections are read like state: a
   signature at the first level, its refusals and prose one level under it.
   Reuse what exists (indentation unit, line repair where it applies); do not
   build a second structure search.
4. **Checking** (`core/check/`), into new `Schema::actions` and
   `Schema::queries`:
   - names start lowercase, unique across actions and queries;
   - implicit part names follow the field rule; two parts on the same side
     with the same name are an error;
   - types resolve like field types: a member type or parameter, a value
     type (a new word becomes a value type and is added to `value_types`), a
     classification type; a two-word subset type is an error ("take `Item`
     and refuse"); a singleton's name is an error;
   - `set of X` / `seq of X` must be named and take the element type;
   - an action's outputs have no `optional (…)` / `many (…)` prefix; a query
     must have outputs and has no refusals;
   - refusal codes start uppercase and are unique within an action.
5. **Messages** in `report/messages`, one `Kind` each, with hints in the
   existing style.

## The example concepts

Rewrite the `actions` and `queries` sections of the eleven
`concepts/examples/*.concept` in the decided form (no `_` prefix, implicit
names where the type says it, `optional` where a query's row can be absent).
Keep their prose. Where a prose line plainly states a refusal ("requires a
draft"), turn it into a refusal line (`refuses NotADraft when the item is not
a draft`). They must read with no diagnostics. List every change in your
report so it can be reviewed.

## Tests

- `concepts/bad/actions.concept` and `queries.concept` snapshots: one line per
  new diagnostic kind.
- Rust tests for the checked shape (types resolved, implicit names, shapes,
  value types added) through `spec::read`.
- Add action and query lines to the mistakes test's mutations if they fit its
  oracle (every mistake gets a message).

## Rules of the road

Follow `AGENTS.md` (few, short comments). No new dependencies. No `unwrap`,
`expect`, or `panic` in library code. Use `~/.cargo/bin/cargo`. Do not commit,
push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, `fmt --check`
pass with no warnings; the eleven examples read with no diagnostics; their
generated code still compiles.

## Report back

Files changed, the new written and schema types, line counts of
`crates/spec/src` before (about 4,110) and after, the changes to each example
concept, and judgment calls.
