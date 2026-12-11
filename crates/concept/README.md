# concept

`concept::read` takes the text of one [`.concept` file](../../notes/spec/01-concept-file.md)
and returns a `Reading`. With a readable header, you get two views of the file.

| Caller | View | Example from Publishing |
| --- | --- | --- |
| Editor | Written concept (`reading.concept`) | The name starts at line 13, column 29 in the original text. |
| Code generator | Checked schema (`reading.schema`) | `Published Notes` contains the notes whose `status` is `Published`. [Simple State Form (SSF)](../../notes/ssf/) calls this subset a *stage*. |

The reader reports mistakes in `reading.diagnostics` and uses repairs
to keep checking the rest of the file.

![The reader reports wiht on line 10 and too little indentation on line 13. In the recovered schema, Notes has fields author, title and status, and stages Draft Notes and Published Notes.](docs/images/recovery.svg)

If [two repairs of the same kind](docs/how-it-reads.md#how-does-the-reader-repair-a-line)
give a line different meanings, the reader reports it as unreadable.
An editor can still use the partial schema. Without a readable header,
the reader returns only diagnostics.

## Reading a concept

For [code generation](../codegen/README.md), require a schema and no errors.
In a sibling binary crate, add `concept` to `Cargo.toml`.

```toml
[dependencies]
concept = { path = "../concept" }
```

Put this program in `src/main.rs`. Use `cargo run` to see the two
diagnostics above.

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

Change `wiht` to `with`. Align `a Status` with `a Title`. Run the program again.

```text
Draft Notes
Published Notes
```

## How the reader works

[Follow a complete Publishing file](docs/how-it-reads.md) from indentation
and line syntax to name resolution. For example, the checker validates
the refusal code `NotADraft` and keeps `the note is already published`
as text.

`read` is deterministic and does no I/O. The [API reference](docs/reference.md)
shows what survives an error.

## Development

The workspace requires Rust 1.100. The parser's stack guard needs a C
compiler at build time.

| Command | What it covers |
| --- | --- |
| `cargo test -p concept` | [Tests](tests/), including [recovery after edits](tests/mistakes.rs) and [diagnostic snapshots](../../fixtures/concepts/bad/) |
| `cargo doc -p concept --no-deps` | Types and fields in the public API |
