# Task: an independent cold read of one crate's docs, focused on pictures

You are a newcomer to this repository who knows Rust. Read one crate's docs
top to bottom without reading the source code first:
1. `README.md`;
2. the pages in `docs/`;
3. for `persistence`, also `FORMAT.md`.

Judge the docs against [`notes/writing-guide.md`](../../writing-guide.md) and
the rules in [`crate-docs.md`](crate-docs.md). Above all, judge whether the
pictures help you read.

## How to look at the pictures

Each picture is an SVG in the crate's `docs/images/`. Render it to PNG with
`rsvg-convert`, light and dark, and look at it where the text places it. For
the dark render, `rsvg-convert` ignores `@media (prefers-color-scheme:
dark)`: copy the SVG to your scratch directory, unwrap the dark rules so they
apply unconditionally, and render the copy.

## What to report

**For every picture:**
- **Purpose:** does it show something the text alone doesn't make clear (a
  structure, a mapping, a before and after, a flow of data)? Or does it repeat
  the text, or put text in boxes?
- **First look:** can you understand it with only its lead-in sentence?
  Name anything you had to puzzle over: an unexplained color, mark, arrow,
  dashed line, label, or abbreviation, or an unclear reading order.
- **Placement:** does it appear where you need it, after the terms it uses
  are introduced?
- **Fit with the text:** does it match the text (names, line numbers,
  values)? Anything in the picture the text never mentions?
- **Look:** clutter, crowding, small text, poor contrast in either theme.
- **Verdict:** keep, fix (say exactly what), or remove (say why).

**Missing pictures:** passages that are dense or hard to follow where a
picture would help. For each, say what the picture should show and why prose
or a table isn't enough. Don't ask for pictures that would only be boxes
around the module names.

**Text:** the ten findings that slowed you down most, each with:
- the file and line;
- what you read;
- why it lost you;
- what you needed.

Note any breach of the writing guide.

**Finish with the five changes that would help a newcomer most.**

## Rules

- **Read only:** don't edit anything in the repository. Work from
  `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon`.
- **Write the findings** to
  `/mnt/dev-temporary/sync-engine/scratch/docs-review/<crate>/findings.md`,
  with your PNGs beside them. Don't write to `/tmp`.
- **Be specific:** quote what you saw, and don't propose rewritten prose.
