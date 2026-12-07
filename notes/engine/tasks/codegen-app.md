# Task: generating the app (requests, reactions, views, `after` runs)

Decided: `notes/engine/06-running-compositions.md` (the specification of this
task: read it all) and `notes/compositions/02-language.md` (the meaning of
what is generated). Also read `AGENTS.md`, `crates/codegen/README.md`,
`crates/engine/README.md` (the engine support: `Call`, `Reply`, savepoints,
`faulted`, dispatch traces, entropy, `Wire`), and the `composition` crate's
README (its checked model and the flow tree).

## What to build

`codegen` gains the app: from the concept schemas, the checked app, and the
checked compositions, it writes `app.rs` (included into the application
crate, as concept modules are), exactly as the decided note describes:

- the convention assertions; `Concepts`; per-instance states and action-call
  functions (`Call::{Done, Refused, Aborted, Faulted}`, member checks with
  generated `<Part>NotFound`, savepoints, `where` sections first then `then`
  sections in name order, depth first; dispatch traces for a reaction's
  unhandled refusal); query wrappers with member checks;
- `App::start(initial, Concepts, now, seed, entropy)`, with the startup flow
  and `when started` reactions;
- one method per request returning `Reply`; steps compiled to plain Rust
  (lookups, checks, `if`, `for each` filtered at loop start, handlers,
  `answer` / `fail` / `commit error`);
- one function per view returning `Result<…, NotFound>`; views written in
  code as a trait; `Computations` implemented by `crate::Computing`;
- `after` runs: the generated `AfterRun` payload (stable reaction names and a
  payload version), the pending seq recorded in the triggering flow in the
  order of successful calls, and `app.run_after(now, seed)`;
- the request registry for transports (name, address, decoding inputs with
  `Wire`, encoding answers and error codes);
- the flow tree through `cargo run -p codegen -- flow-tree <app dir>`.

Generated Rust is formatted with `rustfmt` as concept modules are, and reads
like code a person would write.

## Proof: the first acceptance slice

In `crates/examples`, an app over the example concepts
(`fixtures/apps/examples/Blog.app` and compositions under
`fixtures/compositions/examples/blog/`), with tests for every item of the note's
"First acceptance slice": two instances of one concept; a request replayed
through the registry; a handled refusal after writes; a commit-time fault
overriding `commit error`; parent and child `after` runs in order; a
reaction's refusal not caught by an outer handler for the same code (the
whole flow rolls back with the trace).

## Rules

Follow `AGENTS.md`. No new dependencies outside test code. Do not commit,
push, or edit `notes/`. Where the note or the language is ambiguous for
generation, choose the reading closest to their examples, list it, and keep
going.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D
warnings`, `fmt --check`, `cargo doc --workspace --no-deps` pass with no
warnings; a snapshot of the generated `app.rs` for the example app,
regenerated and reviewed; the flow tree snapshot.

## Report back

A request, a reaction, and a view as generated (in full), line counts, and
judgment calls.
