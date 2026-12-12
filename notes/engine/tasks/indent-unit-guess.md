# Task: a better guess for the indentation level after a bad first indent

A level is any number of spaces or one tab, set by the first indented syntax
line. When that line can't set it (mixed tabs and spaces, other whitespace,
or no usable indent), the reader reports the problem and still has to pick a
level to read the rest of the file. Today it often takes the next indented
line's width as one level.

## The case that goes wrong

In the README's Publishing example, indent line 10 with a space followed by
a tab and misspell `with` as `wiht`. The reader reports the mixed indentation
but then takes the next line's 4 spaces as one level (the misspelled opener
hides that the next line is a child). The following lines are misread, and
six extra diagnostics follow.

## What to build

When the first indent can't set the level:
- **space files:** use the greatest common divisor of the following
  space-only indents in the same parsed sections. Here that is 4, 4, 2, 4,
  which gives 2. Keep the existing inference only where it gives a better
  answer, and say where.
- **tabs:** if the following indents are all tabs, the level is one tab.

The goal is that a single bad first indent costs one diagnostic (plus any
real mistakes), not a cascade.

## Tests and done means

- **The case above:** the mixed-indentation error plus the `wiht` repair, and
  no others.
- **The same with bad first indents in 3-, 4-, and 8-space files,** and in a
  tab file.
- **The existing recovery tests still pass.**
- **Rules:** follow `AGENTS.md`. Don't commit, push, or edit `notes/` or
  `crates/*/docs`.
- **Checks:** workspace tests, clippy with `-D warnings`, `fmt --check`.
- **Report:** what changed, and net lines.
