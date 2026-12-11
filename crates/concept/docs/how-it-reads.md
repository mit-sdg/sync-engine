# How the reader works

## How is a file laid out?

Indentation groups fields under `with` and behavior under a signature. A
level is any number of spaces or one tab, the same throughout `state`,
`actions` and `queries`. The first indented syntax line normally sets
it.

Keep the header, section headings and standalone comments at the left
margin. Follow the section order below. Any section can be empty.
Only `queries` can be absent.

In syntax, `--` starts a comment. The reader keeps `--` in prose,
including behavior, rules and refusal conditions.

```text
concept Publishing [Author]  -- Author is a parameter

purpose
  Let authors publish notes.

principle
  Ada drafts a note -- only Ada can see it. She publishes it for everyone.

state
  a set of Notes with
    an Author
    a Title
    a Status that is Draft or Published  -- classification
    unique author and title              -- key for Notes

-- This stage adds a field to notes whose status is Published.
  a set of Published Notes with
    a publishedAt Time

actions
  publish(Note)
    refuses NotADraft when the note is already published
    Set the status to Published and record the publication time.

queries
  published(Author) : many (Note)
    Return the author's published notes.
```

## How does the reader repair a line?

A typo in `with` can hide the start of a block.

```text
  a set of Notes wiht
    an Author
    a Title
    unique author and title
```

Without a repair, the reader could mistake `an Author` and `a Title` for
separate declarations. Errors about indentation and the misplaced key
could bury the typo.

A repair is one small edit to one line. The reader reports an error,
then uses the repaired line to check the rest of the file. Here it reads
`wiht` as `with` and checks the key against the fields of `Notes`.

On line 10 of [Publishing](#how-is-a-file-laid-out), all three slips
give the same error. The hint identifies the repair.

```text
10:3: error: This line is not a declaration or a `Rule:` line.
```

| Slip | Edit (in order) | Hint |
| --- | --- | --- |
| `a set of Notes wiht` | Fix the spelling of `with` | Did you mean `with` instead of `wiht`? |
| `a set Notes with` | Insert the missing keyword | Add `of`. |
| `a set of of Notes with` | Remove the extra word | Remove `of`. |

The reader stops at the first kind of edit that works. All successful
edits of that kind must agree on the meaning. Removing either `of` gives
the same declaration.

Insert `a unique optional Title` before `a Title` on line 12. Now the
two removals disagree.

| Remove | Meaning |
| --- | --- |
| `unique` | A note can lack a title. Notes can share a title. |
| `optional` | Every note needs a distinct title. |

The reader suggests the modifier order. It makes no repair and keeps
the line and its children as `Unrecognized` in the written concept.

```text
12:5: error: This line is not a field, a classification, a `unique` line, or a `Rule:` line.
  Write `optional` before `unique`, each at most once.
```

![Three lines, each tried with spelling or case edits, then inserted keywords, then removed words. In a set Notes with, no spelling edit works, and inserting of before Notes does, so the reader keeps a set of Notes with and tries no removals. In a set of of Notes with, removing either of works and both give the same line, so the reader keeps it. In a unique optional Title, removing unique and removing optional both work but mean different things, so the line stays Unrecognized.](images/line-repair.svg)

### When does a line need an edit?

A line that looks incomplete can continue on the next line. Before
editing, the reader tries a state line as a top-level entry, a block
member and part of a wrapped classification. Each name keeps its
original position.

```text
    a Status that is
      Draft or Published
```

At the left margin or one level in, the reader tries to recover a
declaration or a `Rule:` line. Deeper in, it looks for a block member.
A spelling fix can insert, delete or replace one character or swap
adjacent characters.

| Other edits | Slip | Result |
| --- | --- | --- |
| Change a keyword's case | `a SET of Notes with` | `a set of Notes with` |
| Change the case of a name's first letter | `an author` | `an Author` |
| Supply a parenthesis around a singular member type | `a set of Notes (Note with` | `a set of Notes (Note) with` |

The reader also tries one edit on malformed signatures and refusals.
If a signature remains unreadable, the reader checks the refusal codes
beneath it before dropping the group.

## How does the reader fix indentation?

Does `a Title` mean one title for the whole concept (a singleton) or one
per note (a field)? The reader tries nearby indentation levels and
weighs the corrections across the whole `state` section.

![As written, a Title and unique author and title sit directly under state. There a Title would be a singleton, and the unique line has no collection. As read, both lines move one level deeper into the Notes block, where a Title is a field and the unique line is a key. The move gives one error, IndentedTooLittle at 12:1.](images/indentation.svg)

The key needs a collection. Only `Notes` can hold it, and both fields
must be in scope.

For consecutive lines that move the same distance in the same direction,
the reader reports one indentation error at the first line (`a Title`).

## What does the checker catch?

A line can fit the grammar and still refer to a missing field or subset.
The checker resolves names across the file to build the schema, so
a key can name fields that appear later.

```text
  a set of Notes with
    unique author and title
    an Author
    a Title
    a Status that is Draft or Published
```

### Names

An explicit field name can collide with a name the checker derives.

```text
    a Title        -- the checker derives title
    a title Title  -- DuplicateField, the checker keeps the first field
```

### Types

A field can restrict a reference to a subset. Each value of `Status`
defines a stage of `Notes`.

| Field | What it can refer to |
| --- | --- |
| `a Note` | Any member of `Notes` |
| `a Draft Note` | Only a member of `Draft Notes` |
| `an Archived Note` | `UnknownSubsetMember` because Publishing has no `Archived Notes` |

### Uniqueness

This key lets each author use a title once. Field order makes no difference.

```text
    unique author and title
    unique title and author  -- RepeatedUnique
```

### Signatures

Each input or output takes one type word. To restrict `publish` to drafts,
use a refusal. Each refusal code must start with an uppercase letter
and be unique within the action. The checker keeps the condition as text.

```text
  publish(Draft Note)  -- SubsetPartType
```

```text
  publish(Note)
    refuses NotADraft when the note is already published
```

## Which diagnostics appear, and in what order?

The reader finds indentation errors before the checker resolves names.
It sorts diagnostics by line and column so you can fix them in file order.
Replace `a Title` on line 12 of the [README example](../README.md#reading-a-concept)
with another `an Author`.

```text
10:3: error: This line is not a declaration or a `Rule:` line.
  Did you mean `with` instead of `wiht`?
12:5: error: The field name `author` is already used in this block's scope.
  Give this field a different name, or remove the repeated field.
13:1: error: This line is indented 1 level too little.
  Move the indentation 1 level to the right.
```

The reader keeps the first ordinary error per physical line and drops
warnings on that line. Missing sections count separately.

| Problems on one physical line | What the reader reports |
| --- | --- |
| A tab in the indentation and `wiht` in the declaration | Only `TabInIndentation` |
| Several warnings and no errors | All warnings |
| Header typo `conceptt` and missing `purpose` and `principle` sections | One `MissingSection` per missing section at the header, plus `MalformedHeader` |

Even if the reader cannot recover the header, it checks the sections
and returns [diagnostics alone](reference.md#read-and-reading).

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

Several placements fit the [indentation example](#how-does-the-reader-fix-indentation).
The search minimizes total cost. Ties favor fewer moved lines, then
less total distance.

| Placement of `a Title` and `unique author and title` | Cost | Why |
| --- | ---: | --- |
| Leave both directly under `state` | 2 | `unique` needs a collection. |
| Move only `unique` under `a Title` | 4 | Move one line (1), give the singleton children without `with` (1) and put a key under it (2). |
| Move both into `Notes` | 1 | Both move one level to the right in a single run. |

A *run* groups consecutive lines with the same change in indentation.
A child supports its opener's placement, so moving an intact block
costs more.

| Correction | Cost |
| --- | ---: |
| Start a run | 1 |
| Start on a `with` opener whose next line has deeper indentation in the source | 2 instead |
| Start on a line where layout already reported bad indentation | 0 instead |
| Leave a declaration or set field with an empty `with` block, or give it children without `with` | 1 |
| Put a line where its form does not fit, or put `unique` under a singleton | 2 |

The search skips blank and comment-only lines and counts a wrapped
classification as one line. It starts at depth 1, directly under `state`.
Each later line can stay at the previous depth, return to a shallower
depth or descend one level if the previous line can open a block.

| Previous line | When the search allows children |
| --- | --- |
| Declaration or set field, such as `a set of Notes` | Even without `with` (`MissingWith`) |
| Seq field, such as `a seq of Notes with` | Only when the line ends in `with`. The reader reports `SeqFieldBlock` and checks the block locally. |
| Unreadable line | Only if the next line has deeper indentation in the source |

The search tries depths within two levels of the written depth. If none
fit, it extends the best arrangement so far with the deepest legal placement.

Each arrangement has a stack of enclosing blocks. Each entry records
whether the block is a collection. Arrangements with the same stack have
the same choices and costs ahead, so the search keeps only the best one
per stack. It retraces the winning placements to build the written concept.

The [placement tests](../tests/state_structure.rs) check the written
concept through `concept::read`. The [search tests](../src/recover/structure/tests.rs)
compare ranks against an exhaustive search on short inputs.
