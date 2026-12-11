# concept

`concept` reads and checks `.concept` text. For an introduction to concepts,
see the [root README](../../README.md).

A specification is a `.concept` file with plain sections: `purpose`,
`principle`, `state`, `actions`, and `queries`. The `state` section is
written in SSF (Simple State Form), where each line declares something the
concept keeps. Actions and queries declare inputs and outputs in signatures;
indented lines under a signature describe its behavior. Use two or four
spaces per level throughout the file.

`concept::read` returns three things:

- **what was written**, with the position of each name;
- **the schema**: checked state, action and query signatures with resolved
  types and names, action refusals, and query row shapes;
- **every mistake it found**, each with a line, a column, and a hint.

It takes text and returns data; it reads no files and prints nothing.

## Status

Early, unpublished, and still changing. The reader checks the header, state,
actions, and queries. It keeps behavior prose but does not check effects or
the text after `refuses Code when`.

## Example

Add the crate from elsewhere in the workspace under `[dependencies]`:

```toml
concept = { path = "../concept" }
```

Read a specification and print its diagnostics:

```rust
let reading = concept::read(SOURCE);          // Reading { concept, schema, diagnostics }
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

`concept::read` reports:

```text
12:5: error: The collection field type `People` has no final `s` to remove.
  Write the element type in parentheses, as in `a set of People (Person)`.
```

With `a set of People (Person)`, the file reads with no diagnostics. `reading.schema` then holds two sets: `Groups` (member `Group`, fields `name` and `people`) and `Persons`, the set of the `Person` parameter.

Declare classifications directly in a top-level set or seq block, with
`that is` between the type and its values. For example, `a Status that is
Open or Closed` adds a status field and defines one subset per value. State
rules between subsets in actions or on a `Rule:` line.

The same member types can appear in signatures:

```text
actions
  create(Name) : (Group)
    refuses DuplicateName when a group already has that name

queries
  people(Group) : many (Person)
```

`create` takes `name` and returns `group`. `people` takes `group` and returns
zero or more rows, each with `person`. A type alone supplies the part name;
write `name: Type` to give it a different name. Use `optional (Person)` for
zero or one row, which is different from `(optional Person)`: one row whose
`person` can be absent.

## Reading and diagnostics

`concept::read(&str) → Reading` is the only entry point. `Reading` contains:

- `concept: Option<written::Concept>`: what was written; `None` only when the header cannot be read.
- `schema: Option<schema::Schema>`: the checked concept, resolved as far as possible; consistent only when there are no errors.
- `diagnostics: Vec<Diagnostic>`: all reported errors and warnings, sorted by position.

Each `Diagnostic` has a `kind` (a stable `Kind` that tests match on, so wording can change), a `severity` (`Error` or `Warning`), a position `at` (1-based line and column, counting characters rather than bytes), a `message`, and usually a `hint`. Displaying it prints `line:column: severity: message`, followed by the hint indented on the next line.

The reader keeps going after a mistake, for example, repairing a one-edit misspelling of `concept` or a keyword and still checking the state. Every mistake gets at least one message and may get a few extra ones. The report keeps the first error on each line, drops warnings on those lines, and sorts by position.

## How it fits

[`codegen`](../codegen/README.md) turns the checked schema into Rust.
[`app`](../app/README.md) and [`composition`](../composition/README.md) read
an application's concepts through it before checking what binds and connects
them.

## How a file is read

```text
.concept text
     │
     ▼
Layout                header line, sections, indentation, comments
     │
     ▼
Section readers
  Header              concept name and parameters
  Purpose, principle  prose
  State               join wrapped classifications
                      parse each line as a declaration and as a member
                      repair an unreadable line by one edit
                      choose depths with the fewest corrections
  Actions, queries    signatures, refusals, behavior prose
     │
     ▼
Written concept       what was written, with positions
     │
     ▼
Check                 names, classifications, fields, uniqueness, signatures
     │
     ▼
Schema                the checked meaning


Every step adds to one list of problems.

Problems ──▶ Report ──▶ Diagnostics
             first error on each line, sorted, worded
```

## Module map

- `lib.rs`: connects the reader, recovery, and the report.
- `core/layout.rs`: the header and sections, using shared line, indentation, and comment handling from [`source`](../source/README.md).
- `core/grammar.rs`: line forms, using `concept.pest`.
- `core/wrap.rs`: classifications that span lines.
- `core/tree.rs`: blocks of indented state lines.
- `core/behavior.rs`: signatures and their indented behavior lines.
- `core/check/`: names, types, and state and signature checks.
- `recover/line.rs`: one-edit repairs of parsed lines.
- `recover/structure.rs`: the block structure with the fewest corrections when indentation is wrong.
- `problem.rs`: raw problems before reporting.
- `report/`: which problems to show; kinds, severity, wording, and hints.
- `written.rs`, `schema.rs`: the parsed and checked data types.

## Developing

Requires Rust 1.100 and a C compiler at build time (the `pest` parser pulls in a small native stack guard).

Tests read real `.concept` text through `concept::read`:

- [`fixtures/concepts/examples/`](../../fixtures/concepts/examples/) must read with no diagnostics.
- [`fixtures/concepts/bad/`](../../fixtures/concepts/bad/) files have `.expected` snapshots pinning each message's kind, position, and wording.
- `tests/mistakes.rs` edits state lines, signatures, and refusals. It checks for diagnostics at the edit or its opener and for the original schema after clear repairs.

```sh
cargo test -p concept
UPDATE_EXPECTED=1 cargo test -p concept --test messages  # refresh .expected snapshots; review the diff
cargo clippy --all-targets
cargo fmt
```

## Design notes

- [`notes/spec/01-concept-file.md`](../../notes/spec/01-concept-file.md): the `.concept` file format.
- [`notes/spec/02-actions-and-queries.md`](../../notes/spec/02-actions-and-queries.md): signatures, refusals, and behavior prose.
- [`notes/ssf/`](../../notes/ssf/): what SSF means.
- [`notes/engine/01-parsing.md`](../../notes/engine/01-parsing.md), [`02-checking.md`](../../notes/engine/02-checking.md), [`03-recovery.md`](../../notes/engine/03-recovery.md): reader, checker, and recovery design.
- [`AGENTS.md`](../../AGENTS.md): code guidelines.
