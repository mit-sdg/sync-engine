# source

`source` provides positions, indentation, comment stripping, and diagnostic
formatting for the `.concept`, `.app`, and `.composition` readers. It is an
internal workspace library with no external dependencies.

## Read line depths

Add `source = { path = "../source" }` under `[dependencies]` in a sibling
crate. Pass the significant lines to `Indentation` in file order:

```rust
use source::{Indentation, Strings, lines, without_comment};

let mut indentation = Indentation::default();
for line in lines("app Blog\n  concepts -- concept list\n") {
    let text = without_comment(line.text, Strings::None);
    if text.is_empty() {
        continue;
    }
    let indent = indentation.measure(line, || None);
    assert_eq!(indent.problem, None);
    println!("{}: {text}", indent.depth);
}
```

```text
0: app Blog
1: concepts
```

The first indented line sets the unit: any number of spaces, or one tab. The
reader decides where comments apply and what depth each line should have.
Use `Strings::DoubleQuoted` where the language allows double-quoted strings.

`Diagnostic<Kind>` uses the reader's own kind enum and wording and provides
shared display formatting. The library takes text and returns data; it does
not read files or print diagnostics itself.

## Developing

Run `cargo test -p source` from the workspace root. See the
[crate map](../../notes/compositions/03-naming-and-crates.md) for the boundary
between the shared library and the language readers.
