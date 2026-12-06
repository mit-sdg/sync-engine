# Error recovery: design (proposal)

**Status:** proposal, 2026-12-06, after three review rounds kept finding
"one mistake, two messages" cases. Replaces the recovery rules that grew one
case at a time in `layout.rs`, `state.rs`, and `check/`.

## The goal

When a `.concept` file has mistakes:

1. **One mistake, one message.** A single mistake gives one error, on the line
   that has the mistake (or, for a missing piece, on the line that needs it).
2. **No hidden mistakes.** A second, unrelated mistake still gets its own
   message in the same run.
3. **The best reading.** What was written is recovered as the author most
   likely meant it, so the schema of a file with errors is still useful to an
   editor.

## Why the current recovery keeps failing

A probe applied one ordinary mistake to one state line of each example
concept: 425 files. 40 of them (9%) gave extra messages; keyword typos gave
none, because earlier rounds fixed them one by one.

| Mistake | Files | Extra messages |
| --- | ---: | ---: |
| keyword typo (`wiht`, `sett`, `fo`, `si`, `uniqe`, `optinal`, `adn`, `sqe`) | 82 | 0 |
| missing `or`, tab instead of spaces | 64 | 0 |
| a line indented one level too little | 39 | 19 (+4 reported only elsewhere) |
| junk at the end of a line (`a Reporter !`) | 61 | 6 |
| a type name in lowercase (`a set of flags with`) | 57 | 5 |
| a line indented one or two spaces too far | 122 | 10 |

The failures come from two kinds of damage, each handled today by scattered
patches:

- **Structure.** A line at the wrong depth changes which block every later
  line belongs to. Recovery is a set of local guesses (jump shifts, stray
  lines promoted, empty `with`, missing `with`), each added for one reported
  case, so new combinations keep appearing.
- **Names.** A line that cannot be read leaves names undeclared that later
  lines use. Suppression is a word list consulted at about eight lookup
  sites, each with its own matching (exact, minus a final `s`, first letter
  lowercased), so `flags` versus `Flags` slips through one site and not
  another.

And the rule itself is only checked by hand-picked tests, so each review
round finds a few more cases by thinking up inputs.

## Mechanism 1: the block structure with the fewest corrections

The state reader decides the block structure **after** each line has been
parsed on its own, by choosing the reading that needs the fewest
corrections. This replaces every structural guess with one rule.

### Facts about each line

Each state line is parsed alone, in both positions, which is cheap:

| Fact | Meaning |
| --- | --- |
| `top` | It is a valid line directly under `state`. |
| `member` | It is a valid line inside a block. |
| `opens` | It ends in `with`, so lines must be indented under it. |
| `can_open` | It is a declaration or a set field, so it could take `with`. |
| `failed` | It parses in neither position (already reported). |

A failed line that ends in ` is` or `,`, or whose deeper lines complete it,
is first joined with those lines into one wrapped line, as today.

### The rule

Give every line a depth so that the result is a valid tree, choosing the
depths that need the fewest **corrections**:

| Correction | Cost | Message (at) |
| --- | --- | --- |
| A run of consecutive lines moved by the same number of levels | 1 | "indented N level(s) too far/too little" (first line of the run) |
| An opener with no deeper line after it | 1 | `EmptyWith` (the opener) |
| A `can_open` line with deeper lines but no `with` | 1 | `MissingWith` (the line) |
| A line at the top level that is not `top`, or inside a block that is not `member` | 1 | its unrecognized-line message (the line) |

- A line whose indentation was already reported by the layout reader (a tab,
  an odd number of spaces) can be moved for free: it already has its message.
- A failed line fits anywhere and may have lines under it, at no cost.
- A line that cannot open a block (a value field, a classification, a
  `unique` line, a `Rule:` line, a containment sentence) never has lines
  under it: the lines must be moved.
- **Ties:** prefer the structure as written; then prefer fewer changes of
  shift between consecutive lines (keep lines' indentation relative to each
  other).

The choice is exact, not greedy: a small dynamic program over the lines,
whose state is the current depth (a few levels), so it costs nothing.

### What it does with the cases that fail today

| Written | Chosen reading | Messages |
| --- | --- | --- |
| first field pulled out of its block (`a set of Flags with` / `a Reporter` at the same depth / more fields below) | `a Reporter` is the block's first field | 1: indented too little |
| a middle field pulled out | it stays in the block; later fields stay with it | 1 |
| a declaration pushed one level in under a singleton block (`a set of Sessions with`) | it is top-level again; its fields stay its own | 1: indented too far |
| only a declaration pushed in, its fields correct | the declaration moves back; fields stay | 1 |
| a whole block pushed in | the block moves back together | 1 (one run) |
| `unique a and b` pushed under the field before it | it stays in the block | 1 |
| `a set of Notes` with fields under it | fields belong to `Notes` | 1: `MissingWith` |
| `a set of Tags with` followed by another declaration at the same depth | as written (the tie rule) | 1: `EmptyWith` |

## Mechanism 2: one name table, with failed entries

Every name the checker resolves goes through **one resolver**, which answers
`Found`, `Failed`, or `Missing`. Only `Missing` gives an "unknown name"
message. No other code decides whether to report an unknown name.

- **Failed entries.** Every name that a construct which failed *might* have
  declared is entered as failed:
  - the words of an unrecognized line, and of every line in its discarded
    block, as type names, set names, and qualifiers;
  - the candidate field names of an unrecognized line inside a block (each
    word, and each run of words joined as a derived name), in that block's
    field scope;
  - the words of a rejected declaration (a missing singular, a reserved
    parameter name, a second set with the same member type, a subset of an
    unknown set);
  - a field whose type failed, in its block's field scope.
- **Matching.** Valid names match exactly, always first. Failed entries match
  loosely (letter case ignored, a final `s` ignored), since they only decide
  whether to stay silent, and only after a valid lookup has failed. So a
  valid file's meaning can never change.
- **Scopes.** Type names are concept-wide. Field names belong to a block,
  which also sees its set's fields and the fields of every subset it lies
  inside, computed once and used by every pass (classifications, fields,
  `unique` lines, warnings).

## Mechanism 3: the rule is a test

- **One mistake.** For every kind of mistake in a list, applied to every state
  line of the eleven examples: at most one error; for kinds that are always
  errors (typos, junk), exactly one, on the mistaken line. Today's list: the
  eight keyword typos, missing `or`/`and`, junk at the end, a lowercase type,
  a capitalized field name, one or two spaces too far, two too little, a tab.
- **Two mistakes.** Two always-error mistakes in two different declarations
  with no shared names: both lines get their error, and nothing else.
- Reviewers then add kinds of mistake (one line each) rather than single
  cases; the test finds every instance.

## What moves where

- **`layout.rs`** keeps the characters of indentation only: tabs, odd spaces,
  non-space whitespace, the first line. Levels and jumps leave it (no shift
  tracking).
- **`state.rs`** owns block structure: line facts, wraps, the chosen depths,
  the tree. `no_block`, stray promotion, and the jump rules go.
- **`check/`** gets the name table and the resolver; the rejected-word list
  and its matching rules go.
- **Guideline 12** becomes: the layout reader owns the characters of
  indentation, the state reader owns blocks (using each line's form), the
  grammar owns line forms, the checker owns names.
- **Messages:** `IndentationJump` and `UnexpectedIndent` become
  `IndentedTooFar`, plus a new `IndentedTooLittle`.

## Open points

- The exact tie-breaking, checked against every probe case.
- Whether loose matching of failed entries is too broad (it can only silence
  a message about the same word after another error).
- Message wording for a run of moved lines.
