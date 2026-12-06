# Writing the READMEs for a Rust workspace

You are a writer. Everything you need is in this message. Do not read files,
run commands, or browse; answer in one response with the finished text.

## The project

A Rust rewrite of a framework for **concept design** (Daniel Jackson's idea:
an app is built from small, independent, reusable concepts such as
Publishing, Flagging, or Sessioning, each with its own purpose, state,
actions, and queries, and composed by reactions). Each concept is written as a
`.concept` file, the **specification**: plain sections `purpose`,
`principle`, `state`, `actions`, `queries`. The `state` section is written in
**SSF** (Simple State Form), a small indentation-based language. Example:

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

The specification is the source of truth. At build time, Rust is generated
from it, and the concept's implementation must use that generated interface,
so the code cannot drift from the specification. The engine owns all concept
state, in memory; every **flow** (a chain of actions) is one transaction that
either keeps all its changes or none; promises the state makes are checked
when a flow commits.

## The crates (all in one Cargo workspace; nothing is published yet)

- `spec`: reads a `.concept` file. Returns what was written, the **schema**
  (the checked meaning of the state section: sets, singletons, subsets,
  classifications and their stages, fields and their types, uniqueness,
  containment), and every error and warning with a position and a hint. Text
  in, data out; no input or output. Actions and queries are kept as plain text
  for now, until their syntax is designed. Internally it is organized as
  `core/` (reads valid SSF), `recover/` (repairs a broken line, chooses the
  block structure when indentation is wrong), and `report/` (which messages
  to show, and all wording). Every mistake gets at least one message; it may
  get a few extra ones. Indentation is two or four spaces per level, the same
  throughout a file.
- `codegen`: turns a concept's specification into the Rust interface its
  implementation must use. **Today** it generates from the state: identity
  types, row structs, a plain enum of values for each classification plus an
  enum whose variants carry each stage's fields, a `State`, and a typed `Tx`
  facade with read views, setters, lookups for unique keys, subsets, pairs,
  and sequences. **Planned:** once the syntax of actions and queries is
  designed, it will also generate a trait from the `actions` section that the
  implementation must implement exactly (a missing, extra, or mistyped action
  becomes a compile error), and query signatures. It runs from an app's
  build script (`codegen::build(concepts_dir, out_dir)`), fails the build with
  the specification's own messages, writes one Rust file per concept, removes
  files for concepts that no longer exist, and checks that a file's name
  matches its concept. A command prints the generated module:
  `cargo run -p codegen -- concepts/examples/Publishing.concept`.
- `engine`: the runtime the generated code runs on: an in-memory store,
  identities (opaque, 16 bytes, never reused), and **flows**: one writer at a
  time, with an undo log, so a refusal, a fault, or a broken promise leaves no
  trace. At commit it checks the five promises of the state (every member a
  field mentions is in its set; required fields are present; a subset-typed
  field holds a subset member; containment; uniqueness). Concept code reads
  through views and writes through generated accessors, so the engine can
  change how it stores rows. **Planned:** flows running in parallel
  (actions are already deterministic and replayable: the time and randomness
  come from the flow), persistence, and a wire encoding for identities.
- `examples-app`: a test fixture, not a runnable app. Its build script
  generates code for the eleven example concepts in `concepts/examples/` and
  compiles it; each concept is a module with a hand-written `values` module
  (its value types, such as `Time`) next to the included generated file. Its
  tests run the principles of three concepts as real flows.

How they fit: `spec` → `codegen` → generated Rust in an app's concept
modules → running on `engine`. `examples-app` exercises all three.

Repository layout around them: `concepts/examples/` (eleven example
concepts), `concepts/bad/` (files with mistakes and their expected messages),
`notes/` (design notes: `notes/spec/01-concept-file.md` the file format,
`notes/ssf/` what SSF means, `notes/engine/01-parsing.md`,
`02-checking.md`, `03-recovery.md`, `04-codegen.md`, `05-store.md`),
`AGENTS.md` (code guidelines). Commands: `cargo test` (on this machine
`~/.cargo/bin/cargo`), `cargo clippy --all-targets`, `cargo fmt`,
`UPDATE_EXPECTED=1 cargo test --test messages` (refresh `spec` message
snapshots after a deliberate wording change),
`UPDATE_EXPECTED=1 cargo test -p codegen --test snapshots` (refresh generated
code snapshots). Requirements: Rust 1.88 or later (edition 2024 and `let`
chains); a C compiler at build time (the `pest` parser pulls in a small
native stack guard).

## Real code you may quote (do not invent other APIs)

Using `spec`:

```rust
let reading = spec::read(SOURCE);          // Reading { concept, schema, diagnostics }
for diagnostic in &reading.diagnostics {
    println!("{diagnostic}");             // "12:5: error: The collection field type `People` has no final `s` to remove."
}                                          //  then the hint on the next line
```

A concept module in an app, and an app's build script:

```rust
// src/publishing/mod.rs
pub mod values;                                         // hand-written value types
include!(concat!(env!("OUT_DIR"), "/publishing.rs"));  // generated

// build.rs
codegen::build(&manifest.join("../../concepts/examples"), &out)?;
```

An action against the generated interface, and running it in a flow:

```rust
fn publish(tx: &mut publishing::Tx<'_, '_>, item: publishing::Item) {
    let published_at = publishing::values::Time(tx.now());
    tx.items()
        .set_status(item, publishing::ItemStatus::Published { published_at });
}

let mut store = Store::new()?;
let mut state = publishing::State::new(&mut store)?;
store.flow(42, 0, |flow| {               // the flow's time and random seed
    let mut tx = state.tx(flow)?;
    publish(&mut tx, item);
    Ok::<_, Fault>(())
})?;
```

`ItemStatus::Published` cannot be built without `published_at`, so a
published item without a time is a compile error, and moving to `Archived`
drops it.

## The current READMEs (accurate but uneven; rewrite them)

### crates/spec/README.md

# spec

`spec` reads a `.concept` file: a concept's purpose, principle, state, actions,
and queries. It returns three things:

- **what was written**, with the position of every name;
- **the schema**: the meaning of the state section (written in SSF), with every
  name resolved: sets, singletons, subsets, classifications, fields and their
  types, uniqueness, and containment;
- **diagnostics**, each with a line and column, a message, and a
  hint that says what to do.

It is the first part of the Rust sync-engine. It does no input or output:
text in, data out.

**Status:** early and unpublished (version 0.1.0). The public types still
change. Actions and queries are kept as text until their syntax is designed:
comments are removed and one level of indentation is stripped; any remaining
indentation is kept as written.

## Requirements

- Rust 1.88 or later (the crate uses edition 2024 and `let` chains). It is
  developed on Rust 1.100.
- A C compiler at build time: the `pest` parser pulls in a small native stack
  guard (`psm`, `stacker`).

Use it from another crate in this workspace as a path dependency:

```toml
[dependencies]
spec = { path = "../spec" }
```

## Example

```rust
const SOURCE: &str = "\
concept Grouping [Person]

purpose
  Let people form groups.

principle
  Ana creates a group and adds Bo to it.

state
  a set of Groups with
    a Name
    a set of People

actions
  create (name: Name) : (group: Group)
";

fn main() {
    let reading = spec::read(SOURCE);
    for diagnostic in &reading.diagnostics {
        println!("{diagnostic}");
    }
}
```

`People` does not end in `s`, so the reader cannot tell what one member is
called:

```text
12:5: error: The collection field type `People` has no final `s` to remove.
  Write the element type in parentheses, as in `a set of People (Person)`.
```

With `a set of People (Person)` the file reads with no diagnostics, and
`reading.schema` holds two sets: `Groups` (member `Group`, fields `name` and
`people`) and `Persons`, the set of the `Person` parameter.

## What `read` returns

`spec::read(&str) -> Reading` is the only entry point.

| Field | Holds |
| --- | --- |
| `concept: Option<Concept>` | What was written ([`spec::written`](src/written.rs)). `None` only when the header cannot be read. |
| `schema: Option<Schema>` | The checked state ([`spec::schema`](src/schema.rs)), resolved as far as possible. It is consistent only when there are no errors. |
| `diagnostics: Vec<Diagnostic>` | Reported errors and warnings, sorted by position. |

A `Diagnostic` has a `kind` (a stable `Kind`, which tests match on, so the
wording can change), a `severity` (`Error` or `Warning`), a position `at`
(line and column from 1; columns count characters, not bytes), a `message`,
and usually a `hint`. Displaying it gives the `line:column: severity: message`
form shown above.

The reader keeps going after a mistake. For example, it can repair a one-edit
misspelling of `concept` and still check the state. It aims to report each
mistake where it was made, but an unresolved reference can get its own
message, too.

## How it reads a file

```text
src/
  lib.rs             connects the reader, recovery, and diagnostic policy
  core/
    layout.rs        lines, indentation characters, comments, and sections
    grammar.rs       header and state line forms, using concept.pest
    wrap.rs          classifications that span multiple lines
    tree.rs          blocks of indented lines
    check/           names, stages, fields and types, uniqueness, and containment
  recover/
    line.rs          one-edit repairs for state lines, the header, and headings
    structure.rs     ranked block readings within two levels of each written depth
  problem.rs         raw problems
  report/
    mod.rs           decides which problems to show
    messages/        public kinds, severity, wording, and hints
  written.rs         what was written, with positions
  schema.rs          the checked result
```

The core records problems without deciding which to show. The report keeps the
first error on each line, drops warnings on those lines, and sorts by position.
Missing sections are all reported at the header without taking its error slot.

## Developing

From the workspace root (on this machine, `cargo` is `~/.cargo/bin/cargo`):

```sh
cargo test                                      # every test
cargo clippy --all-targets                      # must be clean
cargo fmt
UPDATE_EXPECTED=1 cargo test --test messages    # refresh message snapshots after a deliberate wording change
```

The tests read real `.concept` text through `spec::read`:

- [`concepts/examples/`](../../concepts/examples/) holds eleven example
  concepts, which must read with no diagnostics.
- [`concepts/bad/`](../../concepts/bad/) holds files with mistakes; each `.expected` file pins every
  message's position and wording. Review the diff after refreshing
  them.
- `tests/mistakes.rs` applies ordinary mistakes to the examples, including
  indentation mistakes in both two- and four-space copies. It checks for a
  message at the edit or its opener, the original schema for clear repairs,
  and that no written state line is lost. When two mistakes are made
  together, it checks for a message on each edited line.

The code guidelines are in [`AGENTS.md`](../../AGENTS.md).

## Design

- The `.concept` file format: [`notes/spec/01-concept-file.md`](../../notes/spec/01-concept-file.md).
- What SSF means: [`notes/ssf/`](../../notes/ssf/README.md).
- How the reader parses: [`notes/engine/01-parsing.md`](../../notes/engine/01-parsing.md).
- What the checker checks: [`notes/engine/02-checking.md`](../../notes/engine/02-checking.md).
- Error recovery: [`notes/engine/03-recovery.md`](../../notes/engine/03-recovery.md).

### crates/codegen/README.md

# codegen

`codegen` turns a checked SSF schema into Rust types and typed accessors for
the in-memory store. Actions are still hand-written Rust functions.

From the workspace root, print an example module:

```sh
cargo run -p codegen -- concepts/examples/Publishing.concept
```

The module includes a fieldless `Status` enum and an `ItemStatus` enum whose
`Published` variant requires a publication time. `ItemFields` uses
`ItemStatus`; `ItemStatus::kind()` returns the fieldless `Status`.

A build script calls `codegen::build(concepts_dir, out_dir)` to read the
concepts and write one Rust file per concept. File stems must match concept
names. Use a separate output directory per input tree: the build helper tracks
its outputs there and removes stale ones. Include each generated file inside
its concept module beside the hand-written `values` module. See
[`examples-app`](../examples-app/) for the layout.

`cargo test -p codegen` checks diagnostics and the printed example modules.
After a deliberate change, refresh the snapshots with
`UPDATE_EXPECTED=1 cargo test -p codegen --test snapshots` and review the diff.

Design: [Generating Rust from a concept](../../notes/engine/04-codegen.md).

### crates/engine/README.md

# engine

`engine` stores generated concept state in memory. One flow can change
several installed concepts; the flow keeps all changes or rolls them back
together. Concept actions read views and write through generated accessors.

Install the generated `State` in a `Store`, run `store.startup(now, seed, …)`,
then run actions with `store.flow(now, seed, …)`. In either closure,
`state.tx(flow)` gives the action its typed access to that concept. A refusal,
fault, or broken promise returns a value rather than panicking.

Run `cargo test -p engine` for transaction tests and
`cargo test -p examples-app` for actions against the generated API.

Design: [The store and transactions](../../notes/engine/05-store.md).

### crates/examples-app/README.md

# examples-app

This build fixture compiles the Rust types and accessors generated for the eleven
[example concepts](../../concepts/examples/). It is not a runnable app.

From the workspace root, run:

```sh
cargo test -p examples-app
```

The tests exercise Publishing, Flagging, and Sessioning as plain Rust actions
against the generated accessors. Each concept owns its value types. For example,
[`publishing/mod.rs`](src/publishing/mod.rs) includes the generated items
and declares the hand-written [`publishing::values`](src/publishing/values.rs)
module that supplies `Time`.

See [`codegen`](../codegen/) to print a generated module or use the build
helper in another crate.

## What to write

Five files, each complete, in this order, each starting with a line
`=== path ===`:

1. `README.md` at the repository root (new): what this is, the crates and how
   they fit, the status, where to start reading, and the commands.
2. `crates/spec/README.md`
3. `crates/codegen/README.md` (say clearly that it generates the interface
   from the specification, state today and actions and queries later)
4. `crates/engine/README.md`
5. `crates/examples-app/README.md`

How they should read:

- **Human and plain**, like a careful engineer explaining their own project
  to a colleague. Short sentences. No marketing words (powerful, robust,
  seamless, blazing), no "Let's dive in", no emoji, no badges, no "In
  conclusion".
- **Cohesive:** the same terms everywhere (concept, specification, state,
  schema, flow, action, value type), the same section order where it fits
  (what it is; status; a small example with its result; how it fits with the
  other crates; developing; design notes), and the same tone.
- **Each one stands on its own:** someone landing on any crate's README
  understands what the crate is for and where it sits, without reading the
  others first. Link to the others where they connect.
- **Honest about status:** early, unpublished, interfaces still changing;
  say what is planned and not built yet.
- **Accurate:** only the facts, commands, and code above. Keep links relative
  and correct (crate READMEs live in `crates/<name>/`).
- Keep `spec`'s README about the length it is now or shorter; the others can
  be shorter still. The root README is a short map, not a manual.
