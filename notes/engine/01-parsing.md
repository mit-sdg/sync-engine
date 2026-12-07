# Parsing `.concept` files

## Decision

A small hand-written **layout reader**, plus a **pest grammar** for the SSF
line forms.

```text
.concept text
   │
   ▼  core/layout.rs    lines, indentation characters, comments, the header line, the sections
   ▼  core/grammar.rs   each line with concept.pest; the only module that sees pest
   ▼  core/wrap.rs      wrapped classifications
   ▼  core/tree.rs      the blocks of state lines
   ▼  core/check/       names, plurals, subsets, stages, fields, uniqueness, containment, warnings
   ▼  schema.rs         the checked result

recover/ repairs a broken line (line.rs) and chooses the block structure when
indentation is wrong (structure.rs); report/ decides which problems to show
and holds every message's wording.
```

## The layout reader

The reader owns everything that grammar tools handle badly:

- the indentation unit: two or four spaces, set by the file's first indented
  line and the same throughout;
- rejecting indentation that is not ASCII spaces (a tab, a no-break space, an
  ideographic space), indentation that is not a whole number of levels, and
  jumps of more than one level, once per line;
- reading the first non-blank line at the left margin whatever its
  indentation, with one message if it is indented, so an indented header is
  still parsed and the concept still checked;
- skipping one leading byte-order mark;
- keeping blank lines from changing the indentation. `--` comments are
  removed only where text is parsed (the header, section keywords, state
  lines, actions, queries); purpose, principle, and the text after `Rule:`
  are prose and keep `--` as written. A comment-only line in state counts as
  blank;
- splitting the file into the header and the five sections. Every
  left-margin line ends the current section; the body of an unknown heading
  is skipped, unless the heading is one edit from a section name (`State`),
  in which case it is read as that section. The first line is the header
  only if it is neither a section keyword nor one edit from one, so a
  header-less file starting with `purpse` reads that line as `purpose`.
  Indented lines before the first section get one message per run (and no
  indentation message). A repeated section is reported and its lines are
  appended to the first one, so nothing in it is hidden. Section order is
  checked against the section just before, so one moved section gives one
  message;
- keeping purpose and principle as prose with paragraph breaks, and actions and
  queries as raw text with locations;
- keeping each line's original text and location.

`core/tree.rs` builds the tree of state lines from indentation alone, starting at
depth 0, so a jump on the first line never hides the lines after it. Only a
declaration or a set field takes a block (a line ending in `with`); lines
indented under anything else are reported as unexpected indentation.

A line is parsed on its own first. Only when it fails **and** ends in ` is` or
`,` are the lines under it joined as a wrapped classification
(`a Stage is` / `  Draft or Published`). Each name on a continuation line keeps
its own line and column, and anything indented under a continuation line is
unexpected indentation.

A line that matches no form is kept in "what was written" as unrecognized,
and the lines under it are still read for their own syntax errors. The
checker treats its words as names that failed (no "unknown name" errors for
them). A failed line with lines under it is joined with them and tried as a
classification, so a classification may wrap at any word; if the join fails
too, it gives one message, at its first line. Lines indented under a line
that takes no block are reported once (not again if their indentation was
already reported); under a field or `unique` line they are then read as
members of the enclosing block. Under a `seq` field (one message:
`SeqFieldBlock` with `with`, unexpected indentation without), under a
containment sentence, and under an unrecognized line (no indentation message,
since the broken line may have been meant to take a block), they are read for
syntax only.

A line that jumps more than one level is read one level below the previous
line. If the next line is at the jumped line's written depth, only the jumped
line was shifted. Otherwise the whole block was shifted, and every line is
read relative to it until one is shallower than the jumped line, so a shifted
block gives one message and keeps its shape. Words of every line under an
unrecognized line count as failed names too.
Indentation messages are not given in purpose and principle, which are prose. A repeated section's state is read occurrence by
occurrence, so no block crosses a heading. `Rule:` needs text after it.

A malformed header does not stop reading: the sections and state lines are
still read and their syntax errors reported. Only checking needs a valid
header.

## The grammar

`concept.pest` has a rule for the header and one rule per SSF line form: top-level declarations, fields,
collection fields, classifications, uniqueness lines, containment sentences,
and `Rule:` lines. Each state line is parsed on its own, so one bad line never
hides another, and all errors come back together.

The grammar fixes two details of the forms: the modifiers come in one order,
each at most once (`an optional unique Phone`; `unique optional` gets a hint),
and a list of two or more names needs its final `or` or `and`
(`Draft, Published, or Archived`; `Draft, Published` is rejected).

Why pest:

- the grammar is a readable file of its own, which the lead designer preferred
  over a hand-written parser;
- it is the most used option (about 99 million downloads in the 90 days before
  December 2026, updated November 2026);
- its built-in uppercase and lowercase letter rules give the case rule in any
  cased script with no extra code;
- actions, queries, and the composition language will bring nested
  expressions, which is where a grammar earns its keep.

How its weak points are handled:

| Weak point | Handling |
| --- | --- |
| Walking pest's untyped parse tree is long and can hide panics | Confined to `grammar.rs`, which converts the tree into typed data. A broken assumption reads as a line that does not parse (or a malformed header), never a panic. A no-panic test feeds random text through the entry point. |
| Keywords and field names are both lowercase words | The grammar's keyword rule requires a word boundary after each keyword. |
| pest's raw errors list expected rules | Never shown to users. Common mistakes get specific messages, with suggestions, in `report/messages`. |
| Indentation in pest is hard to read | Not done in pest; the layout reader does it. |

## Build cost

pest 2.9 needs a C compiler at build time. Its standard-library feature pulls
in a stack-overflow guard (`psm` and `stacker`) that compiles a little native
code through `cc`, and pest's own helper crate enables that feature, so it
cannot be switched off from here. Rust already needs a C toolchain's linker on
every major platform, so in practice this adds little. The reader's dependency
tree is about two dozen crates (December 2026).

## Unicode

- **Normalization.** Each name is normalized (NFC) when it is read, so "É"
  written as one character and as "E" plus an accent are the same name. The
  file itself is not normalized, so columns in messages always count the
  characters as written. Names may contain combining marks. This needs the
  `unicode-normalization` crate.
- **Field names derived from types.** `an Item` gives the field `item` by
  lowercasing the first letter with Unicode's standard, locale-independent
  lowercasing. Azerbaijani expects "I" to lowercase to "ı", which this does
  not do; authors write the field name explicitly when it matters.

## Editor support

tree-sitter is for the editor, later, not the engine: it needs a C scanner for
indentation and a JavaScript grammar. When highlighting is added, its grammar
runs over the same `concepts/` test files in CI, so the two grammars cannot
drift apart unnoticed. Live checking calls the `concept` crate directly.

## How this was decided

The first proposal was a hand-written parser; the lead designer asked for a
grammar-based option instead. Advisor round 08
(`../advisors/08-code-guidelines-and-parser/`): GPT-6.2 Astra recommended pest
for line forms with a hand-written layout reader; Fable 5.2 recommended
hand-written matching for now, and pest once nested expressions arrive. Both
agreed the layout must be hand-written. The lead designer accepted pest plus
the layout reader on 2026-12-06.
