# concept

`concept::read` takes the text of one [`.concept` file](../../notes/spec/01-concept-file.md)
and returns a `Reading`. With a readable header, you get two views of
the file.

An editor uses the written concept (`reading.concept`) to locate names.
In the example below, `Published` starts at line 13, column 29.

A code generator uses the schema (`reading.schema`) to find out what
that name means. The subset `Published Notes` consists of the notes
whose `status` is `Published`.
[Simple State Form (SSF)](../../notes/ssf/) calls this kind of subset a *stage*.

The reader keeps checking after an error. It reads `wiht` as `with` on
line 10 and aligns `a Status` with `a Title`. It reports both mistakes
in `reading.diagnostics` and checks the rest of the file using the
repairs. The position of `Published` still points into the original text.

![The reader reports wiht on line 10 and too little indentation on line 13. In the recovered schema, Notes has fields author, title and status, and stages Draft Notes and Published Notes.](docs/images/recovery.svg)

If two [repairs of the same kind](docs/how-it-reads.md#how-does-the-reader-repair-a-line)
give a line different meanings, the reader reports it as unreadable.
An editor can still use the partial schema. If the reader cannot recover
the header, it returns only diagnostics.

## Reading a concept

In a sibling crate, add `concept = { path = "../concept" }` under
`[dependencies]` in `Cargo.toml`.

For [code generation](../codegen/README.md), require a schema and no errors.
This program applies that rule before printing the stages. With the two
mistakes in place, it prints only the diagnostics above.

```rust
use concept::{Severity, read};

fn main() {
    let source = "concept Publishing [Author]

purpose
  Let authors publish notes.

principle
  Ada drafts a note and publishes it.

state
  a set of Notes wiht
    an Author
    a Title
  a Status that is Draft or Published

actions
  publish(Note)
    refuses NotADraft when the note is already published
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

Change `wiht` to `with`. Align `a Status` with `a Title`. The program now
prints both stages.

```text
Draft Notes
Published Notes
```

## How the reader works

The reader uses [indentation and line syntax](docs/how-it-reads.md) to
build the written concept. The checker resolves names across the file
to build the schema. It checks the state, the signatures of actions and
queries, and the refusal codes. It keeps behavior prose and refusal
conditions as text.

`read` is deterministic and does no I/O. The [API reference](docs/reference.md)
describes which parts of a `Reading` survive an error.

## Development

The workspace requires Rust 1.100. The parser's stack guard needs a C
compiler at build time.

Run `cargo test -p concept` for the [tests](tests/), including
[recovery after edits](tests/mistakes.rs) and
[diagnostic snapshots](../../fixtures/concepts/bad/).
Build the type and field documentation with `cargo doc -p concept --no-deps`.
