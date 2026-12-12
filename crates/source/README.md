# source

`source` is a Rust library for reading text one line at a time. It
strips comments and measures indentation. A *reader* parses one file
format. To locate a word, the reader finds its byte offset in the
trimmed line. The method `Line::position` converts that offset to a
line and column in the original input.

The readers for [`.concept`](../concept/README.md), [`.app`](../app/README.md)
and [`.composition`](../composition/README.md) use `source` to read lines
and report *diagnostics*, errors or warnings at a line and column.
Each reader decides which lines to check and what the messages say.
`source` formats the diagnostics.

## Indentation in Campus

This example uses a small `.app` file for an imaginary app called Campus.
The blank line counts as line 2.

```text
app Campus

concepts
  Café as North -- by the library
   Café as South
```

The [`.app` format](../../notes/compositions/01-application-file.md)
requires `concepts` at the left margin and each entry one level in.
The *unit* is the indentation for one level. In Campus, the two
spaces before `Café` on line 4 set the unit. Line 5 starts with
three spaces, one too many.

## Measuring the lines

The function `source::lines` returns a `Line` for each input line,
including blanks. A `Line` is a `Copy` view of the input.
Its `text` field omits surrounding whitespace. The method
`line.position(0)` locates the start of that text in the original line.

The function `without_comment` takes a `Strings` argument so it can
keep `--` inside string literals. The `.app` format has no string
literals. With `Strings::None`, the first `--` starts a comment.
On line 4 the function returns `Café as North`.

One `Indentation` value tracks the unit across lines. Its `measure`
method returns an `Indent` with two fields, `depth` (the number of
levels) and `problem` (an optional indentation problem).

For blanks and lines that contain only a comment, `without_comment`
returns an empty string. The program skips those lines before calling
`measure`, so an indented comment before the `North` entry cannot set
the unit.

Line 4 is the first indented line the program passes to `measure`.
If that first indentation consists of spaces, `measure` counts them
all as one unit. If it mixes tabs and spaces, `measure` asks a
[fallback function](docs/lines.md#what-if-the-first-indentation-is-invalid)
for a unit (`IndentUnit`) to use on later lines. The program passes
`|| None` to leave the unit undecided in that case.

### Run the example

The workspace requires Rust 1.100. Its [member list](../../Cargo.toml)
includes `crates/*`, so Cargo picks up the new crate automatically.

1. From the workspace root, run `cargo new --quiet --bin --vcs none crates/inspect-layout`.
   On success Cargo creates the binary crate without printing anything.
2. Add this line under `[dependencies]` in `crates/inspect-layout/Cargo.toml`.

   ```toml
   source = { path = "../source" }
   ```

3. Copy [Campus](#indentation-in-campus) into `crates/inspect-layout/src/Campus.app`
   exactly as shown, including the comment and the three spaces on line 5.
4. Replace `crates/inspect-layout/src/main.rs` with this program.

```rust
use source::{Indentation, Strings, lines, without_comment};

fn main() {
    let mut indentation = Indentation::default();
    for line in lines(include_str!("Campus.app")) {
        let text = without_comment(line.text, Strings::None);
        if text.is_empty() {
            continue;
        }
        let indent = indentation.measure(line, || None);
        let at = line.position(0);
        println!("{}:{} depth {}  {text}", at.line, at.column, indent.depth);
        if let Some(problem) = indent.problem {
            println!("  {problem:?}");
        }
    }
}
```

Run `cargo run --quiet` in `crates/inspect-layout`. The program prints
the line and column of the first character after indentation. Both
numbers start at 1.

```text
1:1 depth 0  app Campus
3:1 depth 0  concepts
4:3 depth 1  Café as North
5:4 depth 1  Café as South
  NotMultiple { spaces: 3, width: 2 }
```

On line 5, three spaces put `Café` in column 4. With a two-space
unit (`width: 2`), that leaves one extra space. The method `measure`
reports `NotMultiple` and counts the one whole level so the reader
can keep grouping lines after the error.

The corrected variant of Campus is *Aligned cafés*. Remove one space
before `Café` on line 5 of `src/Campus.app` to get this line.

```text
  Café as South
```

Run `cargo run --quiet` again. Both entries start in column 3 and
the program reports no problem.

```text
1:1 depth 0  app Campus
3:1 depth 0  concepts
4:3 depth 1  Café as North
5:3 depth 1  Café as South
```

## Further reading

[How lines keep their positions](docs/lines.md) shows how to locate
`North` by its byte offset, estimate depth after a mistake and format
the diagnostic for line 5. The [crate map](../../notes/compositions/03-naming-and-crates.md)
shows where the readers fit in the build.

## Development

These workspace commands check the crate and build its Rust API documentation.

| Command | What to check |
| --- | --- |
| `cargo test -p source` | All [layout and diagnostic tests](tests/source.rs) pass. |
| `cargo doc -p source --no-deps` | Cargo generates `doc/source/index.html` in the target directory. |
