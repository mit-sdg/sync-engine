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

On line 4, `line.position(3)` locates `é` in column 6. Offset 4 falls
inside `é`, so `line.position(4)` returns column 34, just after
the last character of the comment.

The picture shows the two bytes of `é`. The orange 4 marks the second
byte, and its line leads to column 34. The leading spaces have no
offsets in `line.text`. The lower brackets show what `without_comment`
keeps, the space it trims and the comment.

![Line 4 of Campus. C starts at offset 0 in column 3, é at offset 3 in column 6 and North at offset 9 in column 11. Offset 4, the second byte of é, leads to column 34, after the last character. Line.text includes the comment. without_comment keeps Café as North and trims the space before the comment.](images/columns.svg)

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
with a depth in levels and an optional problem.

If the first indented line uses only spaces, all its leading spaces
count as one unit. If it uses only tabs, the unit is one tab. On that
first line, three spaces give depth one and three tabs give depth three.

Line 4 sets the unit to two spaces. On line 5, `measure` counts one
whole level and reports the extra space. When `measure` finds no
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

The picture compares the two versions of line 5. It omits the header
and blank line. The `.app` reader checks the heading on line 3
separately, so the last two cells are blank. The reader skips `between`
when `measure` reports a problem.

![On line 4, measure and between both return None. In Campus, line 5 has one level and one extra space, so measure returns depth 1 and Some(NotMultiple { spaces: 3, width: 2 }), and the reader skips between. In Four spaces, measure returns depth 2 and None, and between(2, 1) returns Some(TooFar(1)).](images/levels.svg)

## Who reports the mistake?

Each reader turns a problem into a *diagnostic*, an error or warning
at a position. The reader supplies the type `Kind` in
`source::Diagnostic<Kind>` to identify the problem. For `NotMultiple`
on line 5 of Campus, the `.app` reader uses `app::Kind::OddIndentation`.
It points to column 1 where the indentation starts. The first letter
of `Café` is in column 4.

This Rust snippet uses the `app` and `source` crates to construct and
print the same diagnostic.

```rust
let diagnostic = source::Diagnostic {
    kind: app::Kind::OddIndentation,
    severity: source::Severity::Error,
    at: source::Position { line: 5, column: 1 },
    message: "This line is indented by 3 spaces, which is not a whole number of levels.".into(),
    hint: Some("This file uses 2 spaces per level.".into()),
};
println!("{diagnostic}");
```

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
On line 4, `measure` returns depth one and `Some(Mixed)`.
The fallback affects only later lines.

- The `.app` reader passes `|| None`. Line 5 sets the unit to four
  spaces and gets depth one. On line 6, `measure` reports `NotMultiple`.
- A reader that looks ahead can pass `|| IndentUnit::guess(remaining)`,
  where `remaining` iterates over lines 5 and 6. From four and two
  spaces, `guess` infers a two-space unit. Now `measure` returns depth
  two on line 5 and one on line 6.

The reader chooses which lines to pass to `guess`. The function skips
unindented lines and invalid indentation. If the first usable line
uses tabs, `guess` returns the tab unit. For spaces it takes the
greatest common divisor of all the space counts, ignoring tab lines.
Without a usable line it returns `None`.

At the left margin, `measure` returns depth zero without calling
the fallback. A reader that expects indentation there can call
`indentation.infer_unit(|| IndentUnit::guess(remaining))` before
`measure` to set the unit from later lines. The method skips the
function if the reader already has a unit.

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
- For an offset inside a UTF-8 character or past the end of `line.text`,
  `position` returns the column after the last character of `line.text`.
  This includes any comment, even if the reader calls `without_comment`.

## Changing the crate

Use this map to find which rules the readers share and which ones
each reader defines.

| To change | Start here |
| --- | --- |
| Line splitting, columns, comments or indentation | [`layout.rs`](../src/layout.rs) |
| `Position`, `Text` or public exports | [`lib.rs`](../src/lib.rs) |
| Severity and diagnostic formatting | [`diagnostic.rs`](../src/diagnostic.rs) |
| Which lines count or what the message says | The reader, for example [app layout](../../app/src/layout.rs) and [app messages](../../app/src/messages.rs) |
