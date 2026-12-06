# Independent review of `codegen`, `engine`, and the generated code

You are one of two independent reviewers. You have not seen any earlier
review. The repository is read-only for you: do not edit, create, or delete
files in it, and do not commit. You may run read-only commands and the tests
(`~/.cargo/bin/cargo test`; cargo is not on the PATH). Scratch work only under
`/tmp/review-<your model name>-cg/`; delete its build output when you finish.

Repository: `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon`, branch
`rust-engine`, at the commit named in the message that sent you here.

## What the code is

sync-engine builds applications out of concepts (start with `README.md` at
the root). A concept's `.concept` file is its specification. The `spec` crate
reads and checks it (out of scope for this review; use only its public API).

- `crates/codegen` generates, from a concept's checked `state`, the Rust
  interface the concept's code must use: identity types, row structs,
  classification enums (a value enum, and a stage enum whose variants carry
  each stage's fields), a `State`, a `Tx`, and accessors (read views,
  setters, unique-key lookups, subsets, pairs, sequences). It runs from an
  app's build script.
- `crates/engine` runs it: an in-memory store, identities, and flows (one
  writer at a time, with an undo log; a refusal, fault, or broken promise
  leaves no trace). At commit it checks the five promises in
  `notes/ssf/12-promises.md`.
- `crates/examples-app` compiles the generated code for the eleven example
  concepts in `concepts/examples/` and runs three of them through flows.
- Print any generated module: `cargo run -p codegen -- concepts/examples/Sessioning.concept`.
  Snapshots: `concepts/examples/*.rs.expected`.

Design: `notes/engine/04-codegen.md` (what is generated) and
`notes/engine/05-store.md` (the store and flows), plus `AGENTS.md` (code
guidelines; guideline 8: few, short comments).

Today: `crates/codegen` about 2,610 lines, `crates/engine` about 1,960 (plus
tests), generated Sessioning about 190 lines (rustfmt-shaped), all generated
snapshots about 2,180. Rust is pinned to 1.100 (`rust-toolchain.toml`).
Actions and queries are not generated yet (their syntax is not designed);
reactions, persistence, and parallel flows are not built.

**Size matters in this round.** An earlier pass aimed to shrink `codegen` to
about 1,800 lines and `engine` to about 1,500 and did not: both grew. Point
to concrete reductions that keep behavior, with line estimates.

Decided, do not re-raise: value types are plain data (no interior
mutability), a written rule rather than enforced by copying reads; removing a
member removes its own subset memberships, for owned and parameter sets.

## What the lead designer wants

Readable, simple, minimal code: the generated module should read like
hand-written code about that concept; `codegen` and `engine` should be plain
and small. Correctness on valid concepts comes first.

## What to look for

1. **Bugs:** generated code that does not compile or means the wrong thing
   for a valid concept (try concepts beyond the examples: subsets, stages
   inside stages, set fields with pairs, seqs, singletons and singleton
   subsets, parameters); a promise not checked or checked wrongly; a rollback
   that leaves a trace; panics; nondeterminism. Give a concrete input.
2. **Readability:** of the generated code first, then of `codegen` and
   `engine`. Point at specific lines.
3. **Less code:** concrete simplifications that keep behavior (types, layers,
   or machinery that is not needed), with an estimate of lines saved.
4. **Tests:** missing failing cases for a promise or a rollback; redundant
   tests.

Report a bug of any size; a simplification only if it saves about 10 lines
or removes a type or concept.

## What to send back

A ranked list: **kind**, **where**, **problem**, **input** (for bugs; say if
you ran it), **proposal**, **saves**, **risk**. End with **Verdict: HAPPY**
or **NOT HAPPY**, and your estimate of how small `codegen` and `engine` could
be. Under about 1,200 words. Reply in your response.
