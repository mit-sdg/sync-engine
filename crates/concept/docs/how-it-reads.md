# How the reader works

## How is a file laid out?

The [Publishing example](../README.md#reading-a-concept) starts with
`concept Publishing [Author]`. The header names the concept and lists
any parameters in brackets. The header and section headings start at
the left margin. The reader expects `purpose`, `principle`, `state` and
`actions` in that order, followed by an optional `queries` section.
A section can be empty.

Indent each level in `state`, `actions` and `queries` by two or four spaces.
Use the same width throughout. The first indented line of syntax normally
sets that width. Indent fields one level under the line ending in `with`.
Indent behavior one level under its action or query signature.

In syntax, `--` starts a comment. In prose, the reader keeps `--` as text.
That includes indented purpose and principle paragraphs, behavior prose,
rules and refusal conditions. Put a standalone comment at the left margin.

## How does the reader repair a line?

In `a set of Notes wiht`, the reader swaps the last two letters of
`wiht`. The repaired `with` opens a block, so the reader treats the
next line, `an Author`, as a field of each note.

Before editing a state line, the reader tries it both as a top-level
entry and as a block member. It also checks for a classification that
spans lines. For example, `a Status that is` can continue with
`Draft or Published` on the next indented line. Each name keeps its
original position.

If neither reading works and no continuation fits, the reader tries
one edit. At the left margin or one level in, it looks for a declaration
or a `Rule:` line. Deeper in, it looks for a block member. It tries the
following edits in order.

1. Correct a keyword's spelling or case, or change the case of a name's
   first letter. A spelling edit inserts, deletes or replaces one
   character, or swaps adjacent characters.
2. Insert a keyword, as in `a set Notes with` where `of` is missing.
   The reader can also supply a missing parenthesis around a singular
   member type.
3. Remove a word, as in `a set of of Notes with`.

The reader stops at the first kind of edit that works. It accepts a
repair only if all successful edits of that kind agree on the meaning.
Deleting either `of` in the last example gives the same declaration,
so the reader keeps the declaration and reports the extra word.

In `a unique optional Title`, deleting `unique` leaves an optional title
that notes can share. Deleting `optional` makes a distinct title mandatory
for every note. Since the repairs disagree, the reader reports the error
and keeps the line and its children as `Unrecognized` in the written concept.

The reader also tries one edit on malformed signatures and refusal
lines. If it cannot recover a signature, it still checks the refusal
codes beneath it before dropping the group.

## How does the reader fix indentation?

The words `a Title` can declare a field of each note or a singleton,
one title for the whole concept. As written here, `a Title` lines up
with the declaration of `Notes`, which would make it a singleton.

```text
state
  a set of Notes with
    an Author
  a Title
  unique author and title
```

The last line declares a unique key. It needs a collection, so it
cannot stand directly under `state` or belong to the singleton.
The reader moves the last two lines into the `Notes` block.

```text
state
  a set of Notes with
    an Author
    a Title
    unique author and title
```

The reader tries nearby indentation levels for each line and keeps the
arrangement that needs the fewest corrections across the section.
When consecutive lines move the same distance in the same direction,
the reader reports one indentation error for the block. It points to
the first line, `a Title`.

## What does the checker catch?

The checker resolves names in the written concept to build the schema.
It can use declarations from later in the file. For example, a `unique`
line can precede the fields it names.

### Names

The checker derives the field name `title` from `a Title`. If the block
contains another `a Title`, the checker reports a duplicate and keeps
the first field.

### Types

In Publishing, the classification `a Status that is Draft or Published`
defines the stages `Draft Notes` and `Published Notes`. A field of type
`Draft Note` can refer only to a note in `Draft Notes`. The checker
rejects `Archived Note` because `Notes` has no subset called
`Archived Notes`.

### Uniqueness

The key `unique author and title` means no two notes by the same author
can share a title. The checker ignores field order, so it rejects
`unique title and author` as a duplicate key.

### Signatures

A signature takes a single type word per input or output. The checker
rejects `publish(Draft Note)` even though `Draft Note` works as a field
type. Publishing uses `publish(Note)` and declares when the action
refuses. The code `NotADraft` must start with an uppercase letter and
be unique within the action. The condition stays as text.

## Which diagnostics appear, and in what order?

The reader keeps the first error it finds on each physical line and
drops warnings on that line. For example, if the reader finds a tab in
the indentation and then repairs a keyword on the same line, you see
the indentation error. A line without errors can have several warnings.

Missing sections are an exception. The reader reports each missing
section at the header, even if the header has its own error. If the
reader cannot recover the header, it still checks the sections and
returns [diagnostics alone](reference.md#read-and-reading).

The reader sorts the remaining diagnostics by line and column. Suppose
you replace `a Title` on line 12 of Publishing with another `an Author`.
The reader detects the indentation error on line 13 before it checks
field names. In the report, the duplicate field on line 12 comes
before the indentation error on line 13.

## Changing the reader

### Module map

| To change | Start here |
| --- | --- |
| Public entry point and assembly of the written concept | [`read`](../src/lib.rs) and [`core::concept`](../src/core/mod.rs) |
| Section boundaries, comments or indentation width | [Layout](../src/core/layout.rs) and [source lines](../../source/src/layout.rs) |
| Line syntax and the written data for each form | [Grammar](../src/core/concept.pest), [conversion to written types](../src/core/grammar.rs) and [written types](../src/written.rs) |
| Classification continuations or state blocks | [Wrapped lines](../src/core/wrap.rs) and [state tree](../src/core/tree.rs) |
| Signature and behavior grouping | [Behavior](../src/core/behavior.rs) |
| Repairs | [Line edits](../src/recover/line.rs) and [state indentation](../src/recover/structure.rs) |
| Name resolution and schema construction | [Checker](../src/core/check/mod.rs) and [schema types](../src/schema.rs) |
| Diagnostic selection, kinds or wording | [Problems](../src/problem.rs), [report](../src/report/mod.rs), [kinds](../src/report/diagnostic.rs) and [messages](../src/report/messages/mod.rs) |

The design notes cover [parsing](../../../notes/engine/01-parsing.md),
[checking](../../../notes/engine/02-checking.md) and
[recovery](../../../notes/engine/03-recovery.md).

### How the search ranks indentation choices

The search skips blank and comment-only lines in `state` and counts a
wrapped classification as one line. It places the first line at depth 1,
directly under `state`. Each later line can stay at the previous depth
or return to a shallower depth. It can descend one level if the previous
line can open a block.

A declaration or set field can take children even if it lacks `with`.
The reader keeps a seq field's `with` block for local checks and reports
`SeqFieldBlock`. An unreadable line can take a child only if the author
indented the next line more deeply.

For each line the search tries depths within two levels of the written
depth. If no placement fits, it extends the best arrangement so far
with the deepest legal placement.

The search assigns a cost to each correction. Consecutive lines that
move the same distance in the same direction form a run. Moving an
intact block costs more because the child's indentation supports the
opener's placement.

| Correction | Cost |
| --- | ---: |
| Start a run | 1 |
| Start on a `with` opener whose next line has deeper indentation in the source | 2 instead |
| Start on a line where layout already reported bad indentation | 0 instead |
| Leave a declaration or set field with an empty `with` block, or give it children without `with` | 1 |
| Put a line where its form does not fit, or put `unique` under a singleton | 2 |

In the [indentation example](#how-does-the-reader-fix-indentation),
leaving `unique` directly under `state` costs 2. Moving it together
with `a Title` costs 1 for the whole run. The search picks the lowest
total cost. Ties go to the arrangement that moves fewer lines, then
to the one that moves them the shortest total distance.

For each arrangement the search keeps a stack of enclosing blocks.
Each entry records whether the block is a collection. Arrangements with
the same stack have the same choices and costs ahead, so the search keeps
only the best one per stack. It retraces the winning placements to build
the written concept.

The [placement tests](../tests/state_structure.rs) check the written
concept through `concept::read`. The [search tests](../src/recover/structure/tests.rs)
compare ranks against an exhaustive search on short inputs.
