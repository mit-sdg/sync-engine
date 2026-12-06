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
