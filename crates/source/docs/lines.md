# How lines keep their positions

A *reader* parses one file format. The [README program](../README.md#run-the-example)
locates the first character after indentation. The `.app` reader also
needs the position of each name within a line. This page follows
the same Campus file, counting the blank line as line 2.

```text
app Campus

concepts
  Café as North -- by the library
   Café as South
```

## Where does a name start?

The function `source::lines` returns a `Line` for each input line.
Its `text` field omits surrounding whitespace. Pass a byte offset
into that field, starting at 0, to `Line::position`. The method returns
a `Position` in the original input. Lines and columns start at 1.
Columns count Unicode scalar values. A tab occupies one column.

On line 4, `line.text.find("North")` returns `Some(9)`. The eight
characters before `North` in `line.text` take nine bytes because
`é` takes two bytes in UTF-8. The method `line.position(9)` counts
the two leading spaces and eight characters, then adds one because
columns start at 1. That puts `North` at column 11 (2 + 8 + 1).

The reader can keep a name after it drops the input by storing it
in a `Text`, which pairs an owned string with its `Position`.
The `app` crate [re-exports this type as `Name`](../../app/src/lib.rs).

## Which part is a comment?

The `.app` reader calls `without_comment(line.text, Strings::None)`
to remove everything from the first `--` onward. The function also
trims the space before `--`. It returns `Café as North` on line 4.
This slice starts at the same byte as `line.text`, so `North` still
starts at offset 9.

The slice ends at byte offset 14, just before the space in column 16.
The field `line.text` includes the comment and ends at offset 32.
So `line.position(32)` gives column 34, just after the last character.

If an offset falls inside a UTF-8 character or past the end of
`line.text`, `position` uses the end of `line.text`. On line 4,
`line.position(3)` locates `é` in column 6. Offset 4 falls inside
`é`, so `line.position(4)` gives the same column as `line.position(32)`.

The picture shows the two bytes of `é`. The orange 4 marks the second
byte, and its arrow leads to offset 32, the end of `line.text`, in
column 34. The leading spaces have no offsets in `line.text`. The lower
brackets show what `without_comment` keeps, the space it trims and the
comment.

![Line 4 of Campus. C starts at offset 0 in column 3, é at offset 3 in column 6 and North at offset 9 in column 11. Offset 4, the second byte of é, leads to offset 32, the end of line.text, in column 34 after the last character. The field line.text includes the comment. without_comment keeps Café as North and trims the space in column 16 before the comment.](images/columns.svg)

The [`.composition` reader](../../composition/src/layout.rs) passes
`Strings::DoubleQuoted` to keep `--` inside double quotes. Inside
quotes, `without_comment` skips the character after a backslash.

The [`.concept` reader](../../concept/src/core/layout.rs) uses
`Strings::None` on lines of syntax, such as a field declaration.
For prose such as the text of a concept's purpose, the reader uses
`line.text` and keeps `--` within a sentence.

## Why does line 5 still have depth one?

The reader needs a depth to keep grouping lines after a mistake.
The *unit* is the indentation for one level. An `Indentation` value
tracks the unit across lines. Its `measure` method returns an `Indent`
with two fields, `depth` in levels and an optional `problem`.

The `.app` reader skips blanks and lines that contain only a comment.
It checks the header and the `concepts` heading without calling
`measure`. Line 4 is the first indented line it passes to `measure`.
When that first indentation consists of spaces, all of them count
as one unit. With tabs, the unit is one tab. On that first line,
three spaces give depth one and three tabs give depth three.

With the two-space unit from line 4, `measure` counts one whole
level on line 5 and reports the extra space. When `measure` finds no
problem, the `.app` reader also checks the depth of the entry.

Both checks use the `IndentationProblem` enum. Its `between` function
compares two depths and returns `None` if they match. For entries
under `concepts`, the reader calls `IndentationProblem::between(depth, 1)`
with the measured depth and the expected depth of one.

The table lists all five variants and the check that reports each one.

| Check | Variant | When it applies |
| --- | --- | --- |
| `measure` | `InvalidCharacter` | The indentation contains whitespace other than a space or tab. |
| `measure` | `Mixed` | The line mixes spaces and tabs or switches from spaces to tabs or vice versa. |
| `measure` | `NotMultiple { spaces, width }` | The number of leading spaces (`spaces`) is not a multiple of the spaces per level (`width`). |
| `between` | `TooFar(n)` | The measured depth exceeds the expected depth by `n` levels. |
| `between` | `TooLittle(n)` | The measured depth falls short by `n` levels. |

In a variant of Campus called *Four spaces*, replace line 5 with this line.

```text
    Café as South
```

Now `measure` returns depth two and no problem. The `.app` reader
calls `between(2, 1)` and gets `Some(TooFar(1))`.

The picture compares the two versions of line 5 against the two spaces
on line 4. It shows the original indentation beside the text that
`without_comment` returns, so line 4 omits `-- by the library`.
The reader skips `between` when `measure` reports a problem.

![On line 4, measure returns Indent { depth: 1, problem: None } and between(1, 1) returns None. On line 5 of Campus, measure returns Indent { depth: 1, problem: Some(NotMultiple { spaces: 3, width: 2 }) } and the reader skips between. On line 5 of Four spaces, measure returns Indent { depth: 2, problem: None } and between(2, 1) returns Some(TooFar(1)).](images/levels.svg)

## Who reports the mistake?

Each reader turns a problem into a *diagnostic*, an error or warning
at a position. The reader supplies the type `Kind` in
`source::Diagnostic<Kind>` to identify the problem. For `NotMultiple`
on line 5 of Campus, the `.app` reader uses `app::Kind::OddIndentation`.

The [README program](../README.md#run-the-example) prints `5:4` because
`line.position(0)` locates the first letter of `Café`. The `.app` reader
chooses `5:1` for the diagnostic because the indentation starts at
the left margin.

To print this diagnostic in the README's `crates/inspect-layout` project,
add the following line under `[dependencies]` in `Cargo.toml` alongside
`source`. Building `app` also requires a C compiler.

```toml
app = { path = "../app" }
```

Create an `examples` directory in `crates/inspect-layout`. Save this
program as `examples/diagnostic.rs`. It constructs the diagnostic
without reading `src/Campus.app`, so you can keep the corrected file.

```rust
fn main() {
    let diagnostic = source::Diagnostic {
        kind: app::Kind::OddIndentation,
        severity: source::Severity::Error,
        at: source::Position { line: 5, column: 1 },
        message: "This line is indented by 3 spaces, which is not a whole number of levels.".into(),
        hint: Some("This file uses 2 spaces per level.".into()),
    };
    println!("{diagnostic}");
}
```

Run `cargo run --quiet --example diagnostic` in `crates/inspect-layout`.
The `Display` implementation in `source` prints the position, severity
and message. It indents the optional hint by two spaces on a new line.

```text
5:1: error: This line is indented by 3 spaces, which is not a whole number of levels.
  This file uses 2 spaces per level.
```

## What if the first indentation is invalid?

The reader cannot infer a unit from a line that mixes tabs and spaces.
In the *Mixed first entry* variant of Campus, these three lines replace
lines 4 and 5. Each dot represents a space and `⇥` a tab.

```text
⇥··Café as North -- by the library
····Café as South
··Café as West
```

When the unit is unknown and the indentation is invalid, `measure`
calls a fallback function for an optional unit (`Option<IndentUnit>`).
On line 4, `measure` returns depth one and `Some(Mixed)` even if the
fallback supplies a unit. Only later lines use that unit.

The `.app` reader passes `|| None`, so the four spaces on line 5 set
the unit. The two spaces on line 6 fall short of one level. An indented
line has a minimum depth of one, so `measure` returns depth one with
`Some(NotMultiple { spaces: 2, width: 4 })`.

A reader can look ahead while measuring line 4. Suppose `remaining`
is the iterator from `source::lines` just after the reader takes line 4.
The fallback `|| IndentUnit::guess(remaining.clone())` reads lines 5
and 6 from a clone of the iterator. The original iterator still yields
both lines for the reader to measure.

The reader chooses which lines to pass to `guess`. The method skips
unindented lines and invalid indentation. If the first usable line
uses tabs, `guess` returns the tab unit. For spaces it takes the
greatest common divisor of all the space counts, ignoring tab lines.
Without a usable line, `guess` returns `None`.

In *Mixed first entry*, `guess` infers a two-space unit from the four
and two spaces on lines 5 and 6. With that unit, `measure` counts two
levels on line 5 and one on line 6.

The picture measures lines 4, 5 and 6 with each fallback. Line 4 gives
the same result with both. With `|| None`, the unit stays unknown until
line 5. With `guess`, the arrows show `guess` reading lines 5 and 6
while `measure` handles line 4.

![Mixed first entry. Line 4 indents with a tab and two spaces, line 5 with four spaces and line 6 with two. On line 4, measure returns depth 1 and Some(Mixed) with either fallback. With || None, the unit is None after line 4. Line 5 sets a four-space unit, with depth 1 and no problem. Line 6 has depth 1 and Some(NotMultiple { spaces: 2, width: 4 }). With IndentUnit::guess, arrows lead from lines 5 and 6 back to line 4, where the unit becomes two spaces. Line 5 then has depth 2 and line 6 depth 1, both with no problem.](images/fallback.svg)

At the left margin, `measure` returns depth zero without calling the
fallback. If the reader expects indentation there, it can call
`indentation.infer_unit(|| IndentUnit::guess(remaining.clone()))`
before `measure`. The current line still has depth zero. If `guess`
finds a unit, `measure` uses it on later indented lines. When a unit
is already known, `infer_unit` skips the call to `guess`.

### How does the reader estimate depth with a known unit?

For an indented line with a known unit, `measure` calls
`Line::recovered_depth`. Call this method directly to estimate depth
without changing the unit or checking for problems. In an action or
query, the `.concept` reader uses it to check whether a line starting
with `--` has enough indentation for prose (at least two levels).

Start with one level per tab. For a space unit, count each non-tab
character in the indentation as one space and add the number of whole
levels in that count. For a tab unit, count only tabs. An indented
line gets at least one level. A line at the left margin gets zero.

With a two-space unit, `recovered_depth` returns two levels for
line 4 of *Mixed first entry*, one for the tab and one for the two
spaces. The first call to `measure` returns depth one because the
unit is still unknown at the start of that line.

## Which offsets need special handling?

- `source::lines` skips an initial byte order mark.
- `source::lines` trims trailing whitespace before leading whitespace.
  On a whitespace-only line, nothing remains to count as indentation,
  so `line.position(0)` returns column 1.

## Changing the crate

Use this map to find which rules the readers share and which ones
each reader defines.

| To change | Start here |
| --- | --- |
| Line splitting, columns, comments or indentation | [`layout.rs`](../src/layout.rs) |
| `Position`, `Text` or public exports | [`lib.rs`](../src/lib.rs) |
| Severity and diagnostic formatting | [`diagnostic.rs`](../src/diagnostic.rs) |
| Which lines count or what the message says | The reader, for example [app layout](../../app/src/layout.rs) and [app messages](../../app/src/messages.rs) |
