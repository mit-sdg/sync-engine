# concept

`concept::read` takes the text of one [`.concept` file](../../notes/spec/01-concept-file.md).
It checks the state, action and query signatures, and refusal declarations.
It keeps behavior prose and refusal conditions as text. It is deterministic
and does no I/O.

The result is a `Reading`. Use `reading.concept` to find where the author
wrote a name. Use `reading.schema` to see what the name means. Check
`reading.diagnostics` for errors before passing the schema to
[`codegen`](../codegen/README.md).

## Reading a concept

From a sibling crate, add `concept = { path = "../concept" }` under
`[dependencies]` in `Cargo.toml`.

The `state` section uses [Simple State Form (SSF)](../../notes/ssf/).
Here each note has a `Status`. Each possible status defines a subset of
`Notes` called a stage. The program prints the two stages.

```rust
use concept::{Severity, read};

fn main() {
    let source = "concept Publishing [Author]
purpose
  Let authors publish notes.
principle
  Ada drafts a note and publishes it.
state
  a set of Notes with
    an Author
    a Title
    a Status that is Draft or Published
actions
  publish(Note)
    refuses NotADraft when the note is already published
queries
  published(Author) : many (Note)
";
    let reading = read(source);
    let diagnostics = &reading.diagnostics;
    for diagnostic in diagnostics {
        eprintln!("{diagnostic}");
    }
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        return;
    }
    if let Some(schema) = reading.schema {
        for subset in schema.subsets {
            println!("{} {}", subset.qualifier, subset.set);
        }
    }
}
```

```text
Draft Notes
Published Notes
```

## How a file is read

![Layout and section readers produce the written concept. The checker builds its schema. All three contribute problems to the diagnostic report.](docs/images/reading.svg)

A schema can be present even after an error. With `wiht` in place of
`with` on line 7, the reader recovers both stages. The program prints
the diagnostic and returns before printing the stages.

```text
7:3: error: This line is not a declaration or a `Rule:` line.
  Did you mean `with` instead of `wiht`?
```

[How the reader works](docs/how-it-reads.md) follows a file from physical
lines to diagnostics. The [API reference](docs/reference.md) explains
which parts of a `Reading` survive an error.

## Development

The workspace requires Rust 1.100. Building the parser also needs a C
compiler for its stack guard.

Run `cargo test -p concept` for the [tests](tests/), including
[recovery after edits](tests/mistakes.rs) and
[diagnostic snapshots](../../fixtures/concepts/bad/).
Build the type and field documentation with `cargo doc -p concept --no-deps`.
