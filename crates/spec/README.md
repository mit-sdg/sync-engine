# spec

`spec` reads a concept's specification and checks it. (What a concept is:
see the [root README](../../README.md).)

A specification is a `.concept` file with plain sections: `purpose`,
`principle`, `state`, `actions`, and `queries`. The `state` section is
written in SSF (Simple State Form), where each line declares something the
concept keeps; it is indented with two or four spaces per level, the same
throughout the file.

`spec` returns three things:

- **what was written**, with the position of each name;
- **the schema**: the checked meaning of the `state` section, with every name
  resolved (its sets, singletons, subsets, classifications and their stages,
  fields and their types, uniqueness, and containment);
- **every mistake it found**, each with a line, a column, and a hint.

It takes text and returns data; it reads no files and prints nothing.

## Status

Early, unpublished, and still changing. Today `spec` parses and checks the header and the `state` section: sets, singletons, subsets, classifications and their stages, fields and their types, uniqueness, and containment. `actions` and `queries` are kept as plain text for now, comments removed, one level of indentation stripped, the rest kept as written, until their syntax is designed.

## Example

Add the crate from elsewhere in the workspace under `[dependencies]`:

```toml
spec = { path = "../spec" }
```

Read a specification and print its diagnostics:

```rust
let reading = spec::read(SOURCE);          // Reading { concept, schema, diagnostics }
for diagnostic in &reading.diagnostics {
    println!("{diagnostic}");             // "12:5: error: The collection field type `People` has no final `s` to remove."
}                                          //  then the hint on the next line
```

Given a `Grouping [Person]` specification whose `state` section contains:

```text
state
  a set of Groups with
    a Name
    a set of People
```

`spec::read` reports:

```text
12:5: error: The collection field type `People` has no final `s` to remove.
  Write the element type in parentheses, as in `a set of People (Person)`.
```

With `a set of People (Person)`, the file reads with no diagnostics. `reading.schema` then holds two sets: `Groups` (member `Group`, fields `name` and `people`) and `Persons`, the set of the `Person` parameter.

## Reading and diagnostics

`spec::read(&str) → Reading` is the only entry point. `Reading` contains:

- `concept: Option<Concept>` (`spec::written`): what was written; `None` only when the header cannot be read.
- `schema: Option<Schema>` (`spec::schema`): the checked state, resolved as far as possible; consistent only when there are no errors.
- `diagnostics: Vec<Diagnostic>`: all reported errors and warnings, sorted by position.

Each `Diagnostic` has a `kind` (a stable `Kind` that tests match on, so wording can change), a `severity` (`Error` or `Warning`), a position `at` (1-based line and column, counting characters rather than bytes), a `message`, and usually a `hint`. Displaying it prints `line:column: severity: message`, followed by the hint indented on the next line.

The reader keeps going after a mistake, for example, repairing a one-edit misspelling of `concept` or a keyword and still checking the state. Every mistake gets at least one message and may get a few extra ones. The report keeps the first error on each line, drops warnings on those lines, and sorts by position.

## How it fits

`spec` is the first stage of the workspace pipeline: `spec` → [`codegen`](../codegen/README.md) → generated Rust → [`engine`](../engine/README.md). [`codegen`](../codegen/README.md) reads specifications through `spec` to emit Rust interfaces, and [`examples-app`](../examples-app/README.md) exercises the whole chain.

## Module map

- `lib.rs`: connects the reader, recovery, and the report.
- `core/layout.rs`: lines, indentation characters, comments, sections.
- `core/grammar.rs`: header and state line forms, using `concept.pest`.
- `core/wrap.rs`: classifications that span lines.
- `core/tree.rs`: blocks of indented lines.
- `core/check/`: names, stages, fields and types, uniqueness, containment.
- `recover/line.rs`: one-edit repairs of state lines, the header, and headings.
- `recover/structure.rs`: the block structure with the fewest corrections when indentation is wrong.
- `problem.rs`: raw problems before reporting.
- `report/`: which problems to show; kinds, severity, wording, and hints.
- `written.rs`, `schema.rs`: the parsed and checked data types.

## Developing

Requires Rust 1.88 or later and a C compiler at build time (the `pest` parser pulls in a small native stack guard).

Tests read real `.concept` text through `spec::read`:

- [`concepts/examples/`](../../concepts/examples/) must read with no diagnostics.
- [`concepts/bad/`](../../concepts/bad/) files have `.expected` snapshots pinning each message's kind, position, and wording.
- `tests/mistakes.rs` applies ordinary mistakes to every state line of the examples (and four-space copies) and checks for a message at the edit or its opener, the original schema for clear repairs, that no state line is lost, and a message on each line when two mistakes are made together.

```sh
cargo test -p spec
UPDATE_EXPECTED=1 cargo test --test messages   # refresh .expected snapshots; review the diff
cargo clippy --all-targets
cargo fmt
```

## Design notes

- [`notes/spec/01-concept-file.md`](../../notes/spec/01-concept-file.md): the `.concept` file format.
- [`notes/ssf/`](../../notes/ssf/): what SSF means.
- [`notes/engine/01-parsing.md`](../../notes/engine/01-parsing.md), [`02-checking.md`](../../notes/engine/02-checking.md), [`03-recovery.md`](../../notes/engine/03-recovery.md): reader, checker, and recovery design.
- [`AGENTS.md`](../../AGENTS.md): code guidelines.
