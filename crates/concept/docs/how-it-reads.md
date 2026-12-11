# How the reader works

In the [Publishing example](../README.md#reading-a-concept), `a Title`
declares a field of each note. The same words directly under `state`
declare a singleton, one `Title` for the whole concept. The grammar accepts both
readings. The surrounding lines help the reader choose between them.

[`read`](../src/lib.rs) first finds the sections. It then builds a
[written concept](../src/core/mod.rs) from the header, prose, state and
signatures. The checker resolves names only once it has that whole tree.
Each stage can record a problem and keep going.

## Lines and comments

[`source::lines`](../../source/src/layout.rs) skips one initial byte order
mark and numbers the physical lines from 1. It trims each line but keeps
the leading whitespace separately. That gives the reader both the
indentation and a way to translate byte offsets into character columns.

[Layout](../src/core/layout.rs) keeps two views of each line. The syntax
view ends at the first `--`, even inside quotes. A comment at the left
margin disappears altogether. Prose uses the original trimmed line, so
`--` survives in indented purpose and principle text, behavior prose,
rules and refusal conditions. A comment after a refusal code alone
supplies no condition.

## Sections and indentation

Layout takes the first nonblank, noncomment line as a candidate
header unless it recognizes a section heading there. In that case it
starts the section and reports a missing header. If that first
line is indented, the reader reports the indentation at column 1.

Layout expects `purpose`, `principle`, `state`, `actions` and optionally
`queries`, in that order. It reports missing required sections at the
header. A heading can have an empty body.

At the left margin, layout compares the lowercase heading with the
keywords by edit distance. A misspelling within one edit still starts
a section. So does an exact keyword followed by extra words. Both cases
get `UnknownSection`. If layout cannot identify the heading, it skips
the body.

Some lines at the margin belong to the current section. Layout recognizes
state lines starting with `a` or `an` and signatures starting with a name
and an opening parenthesis in actions or queries. This leaves the section
reader a chance to recover the indentation.

Layout reports duplicate and out-of-order headings. Repeated prose
sections share a body. Each occurrence of `state`, `actions` or `queries`
has its own body, so a block cannot cross a heading. In purpose or
principle, an exact heading starts a section even if it is indented.
Layout reports the misplaced heading as `IndentedSection`.

The first significant indent in state, actions or queries normally sets
the unit for all three sections. One level is two or four ASCII spaces.
Prose in purpose and principle has no effect on the unit. Neither do
blank lines or state comments.

If the first indent is invalid, layout looks at the next line with syntax.
It can also do this for an unindented state line before the first indent.
During inference, if a line ends in the word `with`, four or eight
spaces on the next significant line count as two levels. The fallback
unit is two spaces.

Layout hands the section readers a header candidate and bodies of
numbered lines. Even a line with invalid indentation gets a provisional
depth. Layout flags the problem so the next stage can skip a second
indentation error on that line.

## Header and prose

The [grammar](../src/core/concept.pest) expects `concept` followed by
a name and an optional bracketed list of parameters. The concept and
parameter names start with uppercase letters. If the header fails, the
reader tries correcting the case or spelling of the first word. The
lowercase word must be within one edit of `concept`. Even if that
correction makes the whole header parse, the reader reports the error.

Without a readable header, the reader uses an empty name and no parameters
internally. It still checks the sections for independent errors. It then
withholds both the written concept and the schema.

As it converts [grammar matches](../src/core/grammar.rs) into written
data, the reader applies Unicode NFC normalization to every name.
Positions still refer to the original characters. Prose keeps its spelling.
For purpose and principle, the reader joins lines with spaces and
separates paragraphs with two newlines. Blank lines mark paragraph breaks.

## State lines

For each `state` section, the reader sets aside blank and comment-only
lines. It works out which forms the remaining lines can take before it
chooses their depths.

### Two parses and wrapped classifications

[`Forms::parse`](../src/core/tree.rs) tries each new line both as a
top-level entry and as a block member. At the top level it accepts a
declaration or a `Rule:` line. Inside a block it accepts a field, including
a classification, a `unique` line or a `Rule:` line. It keeps both parses
when both succeed.

A physical line can be just the start of a classification. In this
version of Publishing, neither parse succeeds on the first line alone.

```text
    a Status that is -- two stages
      Draft,
      or Published
```

The [wrap reader](../src/core/wrap.rs) looks for continuations when both
parses fail. It also looks when the first line already reads as a value
field or classification. It joins candidate lines with spaces and tries
the longest prefix first.

A line that parses as a member on its own ends the search. So does a
line shallower than the first line of the classification (the head).
The first continuation can align with the head for recovery. Later
lines at the head's depth end the search. A line deeper than the
preceding continuation is left for separate reading.

A successful join gives one member. Each name keeps its physical position,
so `Published` starts in column 10 of the last line. The expected
continuation depth is one level below the head. The reader rechecks
misaligned continuations after placing the head. If no join works, the
reader consumes only the first line.

### One-edit repair

Only a line with neither a parse nor a successful join reaches
[repair](../src/recover/line.rs). Here the measured depth matters. A line
at depth 0 or 1 gets declaration and rule repairs. Deeper lines get member
repairs. The reader tries three ranks in order.

1. Correct a keyword's spelling or case, or change the case of a name's
   initial letter. A spelling edit can insert, delete or substitute one
   character, or swap adjacent characters.
2. Insert a missing keyword or one parenthesis around an explicit singular.
3. Remove one word.

If a keyword correction makes the line parse, the reader skips name
repairs for that word. It stops at the first rank with any successful
parses and compares them without positions. If they agree, the reader
keeps the first repair and maps positions back to the source. In the
[README](../README.md#how-a-file-is-read), correcting `wiht` to `with`
keeps the `Notes` block open.

If the parses disagree, the search stops. In `a unique optional Title`,
removing either modifier gives a valid field with a different meaning.
The line stays unrecognized.

### Choosing depths

Replace the classification in Publishing with `unique author and title`.
This key requires each author and title combination to be unique among
the notes. Now move `a Title` one level to the left. The reader can
still parse line 9 both ways, but the key on line 10 needs a collection.

![At depth 1, Title is a singleton missing with and cannot have a unique key. Moving Title to depth 2 makes it a field alongside author and keeps the key in Notes.](images/state-depth.svg)

Keeping the indentation costs three. The singleton lacks `with` and its
block contains a `unique` line. Moving `a Title` costs one. The reader
chooses the field and reports the move at column 1.

```text
9:1: error: This line is indented 1 level too little.
  Move the indentation 1 level to the right.
```

The [placement search](../src/recover/structure.rs) uses dynamic programming.
It keeps a stack of enclosing blocks for each possible reading of the
lines so far. Each entry tells it whether the block is a collection.
Readings with the same stack have the same choices and costs ahead, so
the search keeps only the best one for each stack. It can do this before
looking up the names `author` and `title`.

The first line goes at depth 1. A line can return to a shallower depth,
stay level or descend one level under a possible opener. Declarations
and set fields can open blocks even if `with` is missing. A seq field
ending in `with` keeps its block for checking but gets `SeqFieldBlock`.
An unreadable line can take a child only if the next line was written
deeper.

The search tries depths within two levels of the measured depth. If no
placement fits that window, it takes the best path so far and appends
the deepest legal placement. It ranks paths by total cost, then by the
number of moved lines, then by the sum of the distances moved.

| Change or conflict | Cost |
| --- | ---: |
| Start a run of consecutive lines moved the same distance in the same direction | 1 |
| Start that run on a `with` opener followed by a deeper line as written | 2 instead |
| Start that run on a line with an indentation error from layout | 0 instead |
| For a declaration or set field, leave `with` empty or attach children without `with` | 1 |
| Use a form at the wrong level or put `unique` under a singleton | 2 |

The reader retraces the winning path to build the tree. It reports a
move at the start of each run unless layout already flagged that line.
At each depth it selects the corresponding parse. If that parse is absent,
an `Unrecognized` entry keeps the text and children. The
[placement tests](../tests/state_structure.rs) cover whole blocks that
move together and lines that stay in place when a neighbor moves.

## Signatures and behavior

Once the state tree is complete, the [behavior reader](../src/core/behavior.rs)
groups lines in actions, then queries. It expects a signature at depth 1
and its behavior at depth 2. A complete signature starts a new group
even when indented too far. An underindented line starting with `refuses`
or `where` stays with the preceding signature unless it starts like a
signature itself.

A signature supplies a name, input parts and optional outputs. The grammar
records the output row shape separately from the count of each part.
Malformed signatures get the same ranked repair search with signature
keywords.

Within a group, `refuses` introduces a code and optional `when` text.
The reader tries a near miss of `refuses` before accepting a line as
prose. For a malformed line beginning with the exact keyword, it tries
ranked repair. The word `where` at the start of a behavior
line is reserved. Other prose stays in the signature, one entry per line.

Even if the signature fails, the reader checks its refusal lines before
discarding the group. This keeps a bad signature from hiding an independent
error in a refusal code.

## Checking

The [checker](../src/core/check/mod.rs) takes the written concept and
builds a schema in passes. Each pass can use names bound by earlier ones.
This lets a subset precede its set and a key precede its fields.

### Names

[Name binding](../src/core/check/names.rs) records distinct parameters,
then one-word set and seq declarations. The member type comes from an
explicit singular or by removing a final `s`. If neither works, the set
keeps its name and block with no known member type.

A member type matching a parameter makes that parameter the owner.
Each parameter still without a set gets an implicit one. In Publishing,
this step adds `Authors` for `Author`.

The checker binds singletons next. A singleton cannot reuse a set name
or member type. With all base sets in place, the checker binds declared
subsets. A subset pairs a qualifier with a base. A set or seq subset
names the base set. A singleton subset names its member type. Qualifiers
are local to the base set.

If a declaration fails to bind, the checker still checks its block
locally. This catches problems inside a duplicate declaration without
adding its fields to the first declaration.

### Classifications and stages

For each block the checker [indexes field names](../src/core/check/resolve.rs),
including those in nested blocks. It [binds classification types](../src/core/check/classifications.rs)
only for fields declared directly on a bound top-level set or seq.
This happens before the checker filters out duplicate fields. Even a
duplicate field can therefore contribute a classification and stages
to a recovered schema.

The first definition fixes the order of the values. Later definitions
must list the same values but can give them in a different order.
A repeated value is an error. A list of one value draws a warning.

Each distinct value defines a [stage](../src/core/check/stages.rs) of
the enclosing set. A matching declared subset becomes that stage and
keeps its place in the schema. The checker requires a set declaration
for such a stage, even on a seq. If two classifications on the same set
share a value, the first keeps the stage. Other values can still bind.

### Fields and uniqueness

[Field checking](../src/core/check/fields.rs) visits sets, singletons,
then subsets. A subset can use its base set's fields but cannot redeclare
them. An omitted field name comes from joining the type words and
lowercasing the first letter. The checker normalizes the result to NFC.

For a one-word type, the [resolver](../src/core/check/types.rs) first
looks for a member type. It rejects singleton names and then looks for
a classification type. Any remaining name is a candidate for an opaque
value type. A two-word type needs a qualifier followed by the
corresponding set's member type.

Before registering a value type, the checker rules out names already
in use for a set, subset qualifier or stage value. If the name identifies
just one set with a known member type, the checker recovers a reference
to that set's members. It reports the conflict either way.

A named collection field gives the element type directly. For an unnamed
collection the checker looks up the last word as a set name first.
An explicit singular must agree with that set. Without a matching set,
the checker uses the explicit singular or removes a final `s`. A set
field can have fields and keys for each owner–element pair. A seq
field's children receive local checks only.

Within each block the checker records `unique` modifiers before processing
`unique` lines. It resolves the latter against the field index, so a
field whose type failed still counts as written. It rejects collections
in keys and keys in a singleton's own block. Repeating a field or
repeating a key in another order is an error. A `unique` line naming
an optional field draws a warning.

The checker [warns about suspicious names](../src/core/check/warnings.rs)
as it encounters them. A written field name one edit from `optional`,
for instance, can look like a misspelled modifier. After checking all
blocks it compares pair fields with fields on the element. A shared
name draws a warning and both fields survive.

### Rules and unreadable blocks

The checker walks the written state again to collect `Rule:` text in
source order, including rules nested under fields. It skips unrecognized
branches when collecting rules. Within unreadable blocks it can still
check classification lists for mistakes such as repeated values.

### Actions and queries

[Signature checking](../src/core/check/signatures.rs) merges actions
and queries in source order. Their names share one namespace, so even
an out-of-order query can claim a name before an action. Names must start
with a lowercase letter. Input and output names each have their own scope.

Each part takes one type word. Collection parts need explicit names.
An action can omit outputs. An explicit output list must contain
at least one part. Refusal codes start with an uppercase letter and
are unique per action. Only a query can use `optional` or `many` on the
row. Queries cannot refuse.

If a part fails to resolve, the checker can keep the other parts.
It drops a query if no usable outputs remain. Only parts in retained
signatures contribute value types.

## Diagnostics

Each [problem](../src/problem.rs) records a position and the facts needed
for a message. The [report](../src/report/mod.rs) can use evidence from
other lines. If exactly one set lacks a singular, the report looks at
later subset declarations and field types that refer to an unknown
member type. If those uses all name the same missing member type, the
hint suggests it as the singular.

[Message selection](../src/report/messages/mod.rs) supplies the public
kind, severity, wording and optional hint. The report keeps the first ordinary
error encountered per physical line and drops warnings on those lines.
`MissingSection` is exempt because several missing sections can share
the header position. Only then does the report sort by line and column.
That order of operations lets a layout error take precedence over a
later repair on the same line.

The [API reference](reference.md) gives the conditions for using the
returned data. The design notes explain the division between
[parsing](../../../notes/engine/01-parsing.md),
[checking](../../../notes/engine/02-checking.md) and
[recovery](../../../notes/engine/03-recovery.md).
