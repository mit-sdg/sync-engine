# How the reader works

`concept::read` can report a mistake and still use the surrounding text.
This page follows one file through the reader, from grouping lines to
checking names and reporting errors and warnings.

## How is a file laid out?

The reader uses headings and indentation to group the lines in
[Publishing](../README.md#publishing). Line numbers count blank lines.
Each variant below starts from this file.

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

The header names the concept and its parameters. The app supplies the
identities of the authors through the `Author` parameter. Write the header
and the section headings at the left margin in the order shown. Any
section can be empty. Omitting any heading except `queries` is an error.

A *declaration* introduces data directly under `state`. Line 10 declares
a set of notes. The word `with` opens a *block*, the indented lines that
belong to the declaration. A field describes one fact about each member
of the set. On line 13 the `status` field has a fixed list of possible
values, a *classification*. Each value selects a subset of the notes,
called a *stage*. For example, `Draft Notes` contains just the drafts.

Line 14 defines a *key*, a combination of fields whose values must be
unique together. Each author can use a given title only once.

A *signature* names an action or query and lists its inputs and any
outputs. The lines under a signature describe its behavior. For example,
line 17 names the action `publish` and its input type `Note`. Line 18
gives a reason to refuse the action, the *refusal code* `NotADraft`,
and a condition after `when`.

### Comments and prose

On a line of syntax, such as a declaration or signature, `--` starts
a comment that runs to the end of the line. In prose the reader keeps
`--` and what follows it. On line 7, `-- only she can see it` belongs to
the principle. The same rule applies to behavior descriptions, refusal
conditions and the text of a rule (a line starting with `Rule:`).

In *Commented fields*, a standalone comment starts at the left margin.
The reader skips it without ending the block. The reader also ignores
the comment after `an Author`.

```text
  a set of Notes with
    an Author  -- supplied by the app
-- Each author chooses a title.
    a Title
```

### Indentation levels

The reader counts indentation levels to find which lines belong together.
Use one tab or any positive number of spaces for one level. Use the same
unit throughout `state`, `actions` and `queries`. In Publishing, line 10
sets the unit to two spaces. Line 11 starts at level two, with four spaces.

The first indented line of syntax in these sections sets the unit.
The reader skips blanks, comments and the prose in `purpose` and
`principle` when choosing it.

If the first indentation is invalid or a state line starts at the left
margin, the reader can infer the unit from the next line of syntax.
In *Unindented set*, line 10 ends in `with`, so the reader treats the
four spaces on line 11 as two levels.

```text
state
a set of Notes with
    an Author
```

A *diagnostic* describes an error or warning. Its `Kind` is the stable
Rust identifier for the problem. These kinds distinguish problems with
the unit from problems with the number of levels.

| Indentation | `Kind` |
| --- | --- |
| Mix spaces and tabs on one line or switch between them | `MixedIndentation` |
| Use another whitespace character, such as a nonbreaking space | `IndentationCharacter` |
| Use a partial level, such as three spaces with a two-space unit | `OddIndentation` |
| Use too many or too few whole levels | `IndentedTooFar` or `IndentedTooLittle` |

## How does the reader repair a line?

A typo in `with` can make the fields below it look like separate
declarations. A *repair* is a change the reader assumes without changing
the input. The reader reports the error and uses the repair to keep
checking. The *written concept* records the resulting structure and the
original positions of names.

### When a line needs a repair

The reader first tries a state line both directly under `state` and inside
a block. It also checks whether the line continues on the next line. In
*Split status*, these two lines replace line 13. Together they form one
classification, so neither needs a repair. The reader keeps the original
position of each name on the continuation line.

```text
    a Status that is
      Draft or Published
```

If those attempts fail, the written indentation determines which forms
the reader tries to recover. At the margin or one level in, it tries a
declaration or a rule. Deeper in, it tries a block member such as a field
or a key.

### Which repair wins

In `a set of Notes with`, the reader derives the member type `Note`
by dropping the final `s` from `Notes`. You can give the singular
explicitly in parentheses, as in `a set of Notes (Note) with`.

The reader tries three groups of repairs in order, one change at a time.
A keyword is a word with a role in the syntax, such as `with`.

1. Spelling or case. For a keyword, the reader can add, remove or replace
   one character, swap adjacent characters or change case. For a name it
   can change the case of the first letter.
2. Insertion. The reader can supply a missing keyword or a missing
   parenthesis around a member type.
3. Removal. The reader can remove one word.

An attempt succeeds if the reader can parse the edited line. The reader
finishes the first group with a success and skips all later groups.
It accepts a repair only if all successes in that group agree on the
structure and names. It ignores source positions in this comparison.

Each row shows a separate variant of line 10. The hint identifies the
repair that gives `a set of Notes with`.

| Variant | Line 10 | Repair group | Hint |
| --- | --- | --- | --- |
| Misspelled with | `a set of Notes wiht` | Spelling or case | Did you mean `with` instead of `wiht`? |
| Missing of | `a set Notes with` | Insertion | Add `of`. |
| Extra of | `a set of of Notes with` | Removal | Remove `of`. |

Each variant produces the same error before the hint.

```text
10:3: error: This line is not a declaration or a `Rule:` line.
```

In *Extra of*, removing either `of` gives the same declaration.
The reader accepts that repair.

These variants show the difference between case repairs and inserting
a missing parenthesis.

| Variant | Input | After repair |
| --- | --- | --- |
| Uppercase keyword | `a SET of Notes with` | `a set of Notes with` |
| Lowercase type | `an author` | `an Author` |
| Missing parenthesis | `a set of Notes (Note with` | `a set of Notes (Note) with` |

### When repairs disagree

Two removals can give a field different meanings. The word `optional`
allows a field to be absent. The word `unique` requires distinct values
when present. When both modify a field, `optional` must come first.
In *Reversed modifiers*, this block replaces lines 10 through 14.
Line 12 has the modifiers in the wrong order.

```text
  a set of Notes with
    an Author
    a unique optional Title
```

Removing `unique` allows missing and shared titles. Removing `optional`
requires every note to have a distinct title. The reader keeps the line
and any lines nested under it as `Unrecognized` in the written concept.

### Counting attempts

Each attempt applies one edit to the original line. Even a correctly
spelled keyword can be one edit away from another, such as `set` and
`seq` (sequence). For a name, the reader tries changing the first
letter's case only if no keyword replacement makes the line parse.

In *Missing of* the reader tries three spelling or case edits. It changes
`a` to `an`, `set` to `seq` or `Notes` to `notes`. In *Extra of* it also
tries changing each `of` to `or`, for five attempts. In *Reversed modifiers*
it tries only `a` to `an` and `Title` to `title`.

For these lines the reader tries inserting `a` before the first word
and five keywords (`of`, `that`, `is`, `or`, `and`) before each later word.
That gives 16 attempts for four words and 26 for six. In *Missing of*
the seventh attempt inserts `of` before `Notes`. The reader finishes
all 16 attempts and skips removal. In the other two variants it tries
removing each word in turn.

The picture compares *Missing of*, *Extra of* and *Reversed modifiers*
to show when the reader stops. Read down each column. Each group shows
how many of its edits parse, followed by those edits. A bracket joins
the two removals in a column. Its `=` or `≠` says whether they agree.
The last row shows what the written concept holds.

![Missing of: 1 of 16 insertions parses, adding of, so the reader tries no removals and keeps a set of Notes with. Extra of: 2 of 6 removals parse and agree, so the reader keeps a set of Notes with. Reversed modifiers: 2 of 4 removals parse but disagree, so the line stays Unrecognized.](images/line-repair.svg)

For *Reversed modifiers* the reader suggests the legal order.

```text
12:5: error: This line is not a field, a classification, a `unique` line, or a `Rule:` line.
  Write `optional` before `unique`, each at most once.
```

## How does the reader repair indentation?

Indentation determines whether a title belongs to one note or to the
whole concept.
Directly under `state`, `a Title` declares a *singleton*, one instance
for the whole concept. Inside the `Notes` block, it gives each note a
title. The reader compares placements across the whole section.

*Shifted key* replaces the entire `state` section. Here the title and
the key both start at level one, on lines 12 and 13.

```text
state
  a set of Notes with
    an Author
  a Title
  unique author and title
```

The reader chooses the placement by [cost](#placement-costs) before
it checks the field names. A key compares members of a collection, so
leaving the key directly under `state` costs 2. Here only `Notes` can
contain a key.

A *run* consists of consecutive state lines that move the same number
of levels in the same direction. The reader skips blanks and comments
when counting a run. Moving lines 12 and 13 one level right puts both
under `Notes` in a single run that costs 1. The reader reports a run
at its first line, here line 12, unless it already reported invalid
indentation there.

The picture shows how moving both lines under `Notes` lets the key
refer to both `author` and `title`.

![In Shifted key, only an Author starts under Notes. The reader also places a Title and unique author and title under Notes.](images/indentation.svg)

The reader reports one error for the two lines.

```text
12:1: error: This line is indented 1 level too little.
  Move the indentation 1 level to the right.
```

## What does the reader check?

The reader resolves names and types to build the *schema*, a description
of the data and operations. It collects field names before checking keys.
In *Key first* the key precedes both fields it names. The reader accepts
this block without diagnostics.

```text
  a set of Notes with
    unique author and title
    an Author
    a Title
    a Status that is Draft or Published
```

### Field names and keys

The reader derives `title` from `a Title`. In *Repeated title*, these
lines replace line 12. The second field supplies the same name explicitly.
The reader reports `DuplicateField` and keeps the first field.

```text
    a Title
    a title Title
```

The order of fields in a key makes no difference. In *Repeated key*,
these lines replace line 14. The reader reports `RepeatedUnique` on
the second line.

```text
    unique author and title
    unique title and author
```

### References to set members

A reference identifies a member of a set. A subset selects members of
that set. A field can require a member of a particular subset by putting
its qualifier, such as `Draft`, before the member type. These alternative
fields in `Notes` show what the reader accepts as a reference.

| Field to add | Allowed target | Diagnostic kind |
| --- | --- | --- |
| `a Note` | Any member of `Notes` | None |
| `a Draft Note` | A member of `Draft Notes` | None |
| `an Archived Note` | None, since Publishing has no `Archived Notes` | `UnknownSubsetMember` |

### Signatures and refusals

Each input or output takes one *type word*, a capitalized name such as
`Note`. In *Draft input*, `Draft Note` has two words. The reader reports
`SubsetPartType` for this signature.

```text
  publish(Draft Note)
```

In Publishing, the `publish` action takes a `Note`. Line 18 specifies the
`NotADraft` refusal for a note that is already published. The reader
checks that each refusal code starts with an uppercase letter and
occurs only once per action. It keeps the condition as text. The action
implementation decides when to refuse.

The reader also tries a repair on malformed signatures and refusals.
If it cannot read a signature, it still checks the refusals beneath it.
It then omits that signature and its behavior from the written concept.

## Which diagnostics appear, and in what order?

The reader selects diagnostics by input line, then sorts them by line
and column. Indentation errors concern a line's leading whitespace or
depth. Content errors concern the rest of the line. The reader keeps
the first error of each family on a line and drops warnings on that
line only. Without an error it keeps all warnings.
Each missing required section gets a separate `MissingSection` at the
header. These errors neither displace other errors nor suppress warnings.

These variants show which errors can share a line.

| Variant | Change to Publishing | Result |
| --- | --- | --- |
| Mixed author | Two tabs followed by `an author` on line 11 | `MixedIndentation` at 11:1 and `UnrecognizedLine` at 11:3. The indentation error and the case error belong to different families, so both appear. |
| Missing sections | `conceptt Publishing [Author]` on line 1, then `state` with no `purpose` or `principle` | Two `MissingSection` errors and `MalformedHeader` at 1:1. The reader repairs `conceptt`. |

Even if the reader cannot repair the header, it checks the sections and
returns [diagnostics alone](reference.md#read-and-reading).

In *Repeated author*, the reader finds the indentation error on line 13
before it checks the field names. This replacement for lines 9 through 14
shows why the order of the messages can differ from the order of discovery.

```text
state
  a set of Notes wiht
    an Author
    an Author
  a Status that is Draft or Published
    a Title
```

The duplicate on line 12 comes before the indentation error in the output.

```text
10:3: error: This line is not a declaration or a `Rule:` line.
  Did you mean `with` instead of `wiht`?
12:5: error: The field name `author` is already used in this block's scope.
  Give this field a different name, or remove the repeated field.
13:1: error: This line is indented 1 level too little.
  Move the indentation 1 level to the right.
```

## Changing the reader

If you contribute to the crate, use this map to find the module that
owns each rule.

| To change | Start here |
| --- | --- |
| Public entry point and assembly of the written concept | [`read`](../src/lib.rs) and [`core::concept`](../src/core/mod.rs) |
| Section boundaries, comments or indentation width | [Layout](../src/core/layout.rs) and [source lines](../../source/src/layout.rs) |
| Line syntax and the written data for each form | [Grammar](../src/core/concept.pest), [conversion to written types](../src/core/grammar.rs) and [written types](../src/written.rs) |
| Classification continuations or state blocks | [Wrapped lines](../src/core/wrap.rs) and [state tree](../src/core/tree.rs) |
| Signature and behavior grouping | [Behavior](../src/core/behavior.rs) |
| Repairs | [Line repairs](../src/recover/line.rs) and [state indentation](../src/recover/structure.rs) |
| Name resolution and schema construction | [Checker](../src/core/check/mod.rs) and [schema types](../src/schema.rs) |
| Diagnostic selection, kinds or wording | [Problems](../src/problem.rs), [report](../src/report/mod.rs), [kinds](../src/report/diagnostic.rs) and [messages](../src/report/messages/mod.rs) |

The design notes cover [parsing](../../../notes/engine/01-parsing.md),
[checking](../../../notes/engine/02-checking.md) and
[recovery](../../../notes/engine/03-recovery.md).

### Placement costs

The reader minimizes the total cost of placing the lines in `state`.
Ties favor fewer moved lines, then less total distance.

A line that opens a block is the parent. The lines directly inside
the block are its children. A deeper line after `with` is evidence
that the parent already sits at the intended level. Starting a run
on that parent costs 2 instead of 1. If the reader already reported
invalid indentation there, starting the run costs 0.

The first three rows give alternative costs for starting a run.
The reader adds the last two penalties wherever they apply.

| Reason | Cost |
| --- | ---: |
| Run starts on a line where the reader already reported invalid indentation | 0 |
| Run starts on a `with` opener with a deeper next line in the input | 2 |
| Any other run starts | 1 |
| A declaration or set field has `with` and no children, or children without `with` | 1 |
| A line fits only at a different level, or uses `unique` under a singleton | 2 |

In [Shifted key](#how-does-the-reader-repair-indentation), `a Title`
alone fits at level one as a singleton at no cost. The key changes which
placement wins. These totals compare three choices for lines 12 and 13.

| Placement | Cost | Calculation |
| --- | ---: | --- |
| Leave both under `state` | 2 | The key cannot stand directly under `state` (2). |
| Place only the key under `a Title` | 4 | Move the key (1). The singleton now has a child without `with` (1). A singleton cannot have a key (2). |
| Place both under `Notes` | 1 | Move both lines one level in a single run (1). |

### Which placements the reader tries

The search starts at level one. It ignores blanks and comments and
counts a classification with its continuations as one line. Each next
line can stay at the same level, return to a shallower level or start a
block one level deeper.

A set field gives each member its own set of elements. A `seq` field
gives it an ordered sequence. Among fields, only set fields may have
blocks. The reader still checks a misplaced block for errors. In
*Repeated label*, these lines replace line 14.

```text
    a seq of Tags with
      a Label
      a Label
```

The reader reports `SeqFieldBlock` on the `seq` field and `DuplicateField`
on the second label. It keeps the children in the written concept and
omits them from the schema.

These rules determine when the search can place the next line one level
deeper, even in a file with errors.

| Previous line | When it can take children |
| --- | --- |
| Declaration or set field | Always. If the parent lacks `with`, the reader reports `MissingWith`. |
| `seq` field | Only when the line ends in `with` (`SeqFieldBlock`). |
| Unrecognized line | Only if the next line starts deeper in the input. |

The search tries only levels within two of the written level. If no
arrangement allows a placement in that range, the reader drops the
range limit for that line. It extends only the best arrangement so far,
using the deepest level the rules above allow.

In *Overindented author*, line 11 starts with ten spaces instead of four.

```text
  a set of Notes with
          an Author
```

Ten spaces put `an Author` at level 5, so the search would try levels
3 through 7. After the level 1 declaration, the only choices are level 1
under `state` and level 2 under `Notes`. Both fall outside the range.
The reader places `an Author` at level 2 and reports the difference.

```text
11:1: error: This line is indented 3 levels too far.
  Move the indentation 3 levels to the left.
```

### How the search keeps alternatives

The reader uses dynamic programming to avoid keeping every possible
arrangement. For each line it records a stack of enclosing blocks, from
outermost to innermost. Each entry says whether the block counts as a
collection for a key.

At a given line, arrangements with the same stack offer the same choices
and costs for the remaining lines. The reader keeps only the best
arrangement for each stack. After the last line it retraces the best
arrangement to build the written concept.

In *Shifted key*, an empty stack `[]` puts the current line directly
under `state`. The stack `[Collection]` puts it under the set `Notes`
and `[Other]` puts it under a singleton.

Start with `an Author` under `Notes` on line 11. If the key goes directly
under `state` on line 13, both placements of `a Title` lead to `[]`.
The misplaced key costs 2 either way. Moving `a Title` into `Notes`
adds 1, so the reader discards the path to `[]` that costs 3.

The other two paths end at different stacks. Putting the key under the
singleton gives `[Other]` at cost 4. Putting it under `Notes` gives
`[Collection]` at cost 1. Retracing that path takes the reader back to
`a Title` as a field on line 12.

The picture shows this part of the search. Each column is a stack and
each circle gives the best total for that stack on that line. The dashed
path reaches `[]` at 3 and loses to 2. The blue path is the one the
reader retraces.

![Shifted key, lines 11 to 13. Line 11 starts under Notes at 0. Line 12 goes to the singleton at 0 or the field at 1. On line 13 both paths to the empty stack meet; the reader keeps 2 and drops 3. The key under the singleton costs 4. The key under Notes costs 1, and that path runs back through the field.](images/placement-search.svg)

The [placement tests](../tests/state_structure.rs) check the written
concept through `concept::read`. The [search tests](../src/recover/structure/tests.rs)
compare the chosen cost and tie breakers with an exhaustive search on
short inputs.
