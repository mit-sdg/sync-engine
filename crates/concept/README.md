# concept

A [`.concept` file](../../notes/spec/01-concept-file.md) describes one
*concept*, a part of an app with its own data and operations. The Rust
function `concept::read` checks the text of the file. An editor can use
the result to highlight mistakes. A code generator can use it to generate
Rust types.

## Publishing

This file describes how authors publish notes. The reader (`concept::read`)
accepts it without errors or warnings.

```text
concept Publishing [Author]

purpose
  Let authors publish notes.

principle
  Ada drafts a note -- only she can see it. She publishes it for everyone.

state
  a set of Notes with
    an Author
    a Title
    a Status that is Draft or Published
    unique author and title

actions
  publish(Note)
    refuses NotADraft when the note is already published
    Set the status to Published.

queries
  published(Author) : many (Note)
    Return the author's published notes.
```

The first line is the header. It names the concept (`Publishing`) and lists
its parameters in brackets. A parameter names a type the app supplies.
Here the app identifies each `Author`.

The `purpose` explains the goal. The `principle` gives an example.
The reader keeps the `--` on line 7 as part of that prose.

The `state` section describes the data in
[Simple State Form (SSF)](../../notes/ssf/). Line 10 is a *declaration*.
It introduces a set called `Notes`. Each member is a `Note`. The word
`with` starts a block of indented lines that describe each note.

A *field* records one fact about a note. The reader derives the field
names `author`, `title` and `status` from `Author`, `Title` and `Status`.

Line 13 lists the possible values of `status`. SSF calls this a
*classification*. Each value selects a subset of the notes, called a
*stage*. For example, `Published Notes` contains every note whose
`status` is `Published`.

Line 14 makes `author` and `title` a *key*. A key names fields whose
values must be unique together. Two notes by the same author cannot
have the same title.

An action can change the data. The `publish` action takes one note and
can refuse to publish it. The refusal code `NotADraft` names the reason.
The text after `when` explains when to refuse.

A query reads the data. The `published` query takes an author.
The words `many (Note)` mean it can return any number of rows with
one note per row.

## Two mistakes

The reader can keep checking after an error. This variant replaces
lines 9 through 14 of Publishing.

```text
state
  a set of Notes wiht
    an Author
    a Title
  a Status that is Draft or Published
    unique author and title
```

Line 10 misspells `with` as `wiht`. Line 13 starts two spaces too far
left for a field of `Notes`. A *repair* is a change the reader assumes
without changing the input. Here it reads `wiht` as `with` and treats
`a Status` as aligned with `a Title`.

## What the reader returns

`concept::read` returns a `Reading`, a Rust value that owns its data.
If you store the result in `reading`, look in `reading.diagnostics`
for errors and warnings. Each *diagnostic* describes a problem and
its position in the input.

If the reader recognizes the header as written or after a repair, it
also returns two structures. The *written concept* records the structure
after repairs and keeps the original source positions. The *schema*
records what the names and types mean.

The table shows which structure to use for two questions about line 13
of *Two mistakes*.

| Question | Where to look | Answer |
| --- | --- | --- |
| Where should an editor highlight `Published`? | Written concept (`reading.concept`) | Line 13, column 29, before the indentation repair |
| Which notes belong to `Published Notes`? | Schema (`reading.schema`) | Notes with `status` equal to `Published` |

The picture traces names from the input to the schema after both
repairs. The left column shows the original spelling and indentation.
The orange arrow on line 13 marks the indentation repair. On the right,
the `Notes` box lists the set's fields. The link from `author` points to
`Authors`, the set of authors the app supplies. The boxes below `Notes`
are its stages. The labels at the bottom identify the two errors.

![Two mistakes. The reader reports UnrecognizedLine at 10:3 and IndentedTooLittle at 13:1. It keeps author, title and status as fields of Notes and derives the stages Draft Notes and Published Notes.](docs/images/two-views.svg)

With errors, treat the schema as partial. For example, the reader can
omit a field whose type it cannot resolve. An editor can still offer
the remaining fields as completions. If the header is missing or the
reader cannot repair it, you get only diagnostics.

## Reading a concept

For [code generation](../codegen/README.md), use the schema only when
it exists and the reader reports no errors. This program applies that
rule before printing the names of the subsets. Each name combines a
qualifier (`Published`) with the set name (`Notes`).

The workspace requires Rust 1.100 and a C compiler. The parser uses
native code to check how much stack space remains during parsing.

Use a new Rust binary crate next to `crates/concept`, for example
`crates/read-publishing`. In that crate's `Cargo.toml`, add this line
under `[dependencies]`.

```toml
concept = { path = "../concept" }
```

Save [Publishing](#publishing) as `src/Publishing.concept` in that crate.
Replace its `state` section with [Two mistakes](#two-mistakes).

Put this program in `src/main.rs`. The reader does no I/O and returns
the same results for the same text. The program prints each diagnostic
and checks its severity. Warnings alone allow the program to continue.

```rust
use concept::{Severity, read};

fn main() {
    let reading = read(include_str!("Publishing.concept"));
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

Run `cargo run --quiet` in the binary crate. The program prints two
diagnostics to standard error and nothing to standard output. Each
message starts with the line and column. Line 10 needs a declaration.
The other form the message mentions, `Rule:`, introduces a rule in prose.

```text
10:3: error: This line is not a declaration or a `Rule:` line.
  Did you mean `with` instead of `wiht`?
13:1: error: This line is indented 1 level too little.
  Move the indentation 1 level to the right.
```

1. On line 10 of `src/Publishing.concept`, change `wiht` to `with`.
2. On line 13, add two spaces before `a Status` to align it with `a Title`.

Run `cargo run --quiet` again. The program prints both stages to standard
output and nothing to standard error.

```text
Draft Notes
Published Notes
```

## Further reading

[How the reader works](docs/how-it-reads.md) explains how it chooses
repairs, checks names and selects diagnostics.
The [API reference](docs/reference.md) maps file syntax to Rust types
and fields, including what the reader keeps after an error.

## Development

These workspace commands check the reader and build its Rust API documentation.

| Command | What to check |
| --- | --- |
| `cargo test -p concept` | All [tests](tests/) pass, including [recovery](tests/mistakes.rs) and [diagnostic snapshots](../../fixtures/concepts/bad/). |
| `cargo doc -p concept --no-deps` | Cargo generates `doc/concept/index.html` in the target directory. |
