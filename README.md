# sync-engine

sync-engine is a framework for building applications with concept design. An
application is made of small, independent concepts, such as `Publishing`,
`Flagging`, or `Sessioning`. Each concept has its own purpose, state, actions,
and queries, and never refers to another concept; reactions compose concepts
into the application's behavior. Background on concept design is collected at
<https://61040.github.io/fa26/resources/>.

Each concept is written as a `.concept` file, its **specification**, with
plain sections for `purpose`, `principle`, `state`, `actions`, and `queries`.
The `state` section is written in **SSF** (Simple State Form), a small
indentation-based language.

The specification is the source of truth. At build time, Rust is generated
from it, and the concept's implementation must use that generated interface,
so the code cannot drift from the specification. The engine owns all concept
state, in memory. Every **flow** (a chain of actions) runs as one transaction
that keeps all its changes or none, and the promises the state makes are
checked when the flow commits.

## Status

Early work in a single Cargo workspace. Nothing is published yet, and interfaces are still changing.

Today the workspace reads and checks the `state` section, generates Rust interfaces from it, and runs single-writer in-memory flows with commit-time promise checks. Actions and queries are kept as plain text until their syntax is designed. Generating action traits and query signatures, parallel flows, persistence, and a wire encoding for identities are planned.

## Example

A concept specification ([`concepts/examples/Publishing.concept`](concepts/examples/Publishing.concept)):

```text
-- Publishing.concept

concept Publishing [Item]

purpose
  Let an item be prepared in private, made public, and later withdrawn.

principle
  Ari drafts a post; nobody else can see it. She publishes it, and it becomes
  visible, with the time it was published. Later she archives it: it is no
  longer visible, and it no longer has a published time.

state
  a set of Items with
    a Status is
      Draft, Published, or Archived

  a set of Published Items with
    a publishedAt Time

actions
  draft (item: Item)
    the item becomes a draft
  publish (item: Item)
    requires a draft; it becomes published, and publishedAt is now
  archive (item: Item)
    requires a published item; it becomes archived

queries
  _status (item: Item) : (status: Status)
  _published () : many (item: Item, publishedAt: Time)
```

## Crates

The crates form a pipeline: `spec` → `codegen` → generated Rust in an app's concept modules → `engine`. `examples-app` exercises all three.

- [`crates/spec`](crates/spec/README.md): reads a `.concept` file and returns what was written, the checked **schema**, and diagnostics with positions and hints.
- [`crates/codegen`](crates/codegen/README.md): turns a concept specification into the Rust interface its implementation must use (state today; action traits and query signatures once their syntax is designed).
- [`crates/engine`](crates/engine/README.md): the in-memory runtime: opaque identities, transactional flows with an undo log, and commit-time promise checks.
- [`crates/examples-app`](crates/examples-app/README.md): a test fixture (not a runnable app) that generates and compiles the eleven example concepts and runs principles as flows.

## Where to start reading

- [`concepts/examples/`](concepts/examples/): eleven example concept specifications.
- [`concepts/bad/`](concepts/bad/): specifications with mistakes and their expected diagnostic messages.
- [`notes/spec/01-concept-file.md`](notes/spec/01-concept-file.md): the `.concept` file format.
- [`notes/ssf/`](notes/ssf/): what SSF means.
- `notes/engine/`: design notes for the workspace:
  - [`01-parsing.md`](notes/engine/01-parsing.md)
  - [`02-checking.md`](notes/engine/02-checking.md)
  - [`03-recovery.md`](notes/engine/03-recovery.md)
  - [`04-codegen.md`](notes/engine/04-codegen.md)
  - [`05-store.md`](notes/engine/05-store.md)
- [`AGENTS.md`](AGENTS.md): code guidelines.

## Developing

Requires Rust 1.88 or later (edition 2024 and `let` chains) and a C compiler at build time (the `pest` parser pulls in a small native stack guard).

```sh
cargo test                                              # run every test
cargo clippy --all-targets                              # lint
cargo fmt                                               # format
cargo run -p codegen -- concepts/examples/Publishing.concept   # print a generated module
UPDATE_EXPECTED=1 cargo test --test messages            # refresh spec message snapshots
UPDATE_EXPECTED=1 cargo test -p codegen --test snapshots # refresh generated code snapshots
```
