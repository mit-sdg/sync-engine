# Parsing `.concept` files

## Decision

A small hand-written **layout reader**, plus a **pest grammar** for the SSF
line forms.

```text
.concept text
   │
   ▼  lines.rs      hand-written: lines, indentation, comments, locations
   ▼  sections.rs   hand-written: header and the five sections
   ▼  state.pest    grammar: one rule per SSF line form
   ▼  state.rs      turns pest's parse tree into typed "what was written" data
   ▼  check.rs      names, plurals, subsets, classifications, uniqueness, warnings
   ▼  schema.rs     the checked result
```

## The layout reader

The reader owns everything that grammar tools handle badly:

- rejecting tabs, indentation that is not a multiple of two spaces, and jumps
  of more than one level;
- stripping `--` comments, and keeping blank and comment-only lines from
  changing the indentation;
- splitting the file into the header and the five sections;
- keeping purpose and principle as prose with paragraph breaks, and actions and
  queries as raw text with locations;
- building the tree of state lines from indentation alone, keeping each line's
  original text and location.

A line ending in `with` opens a block of children. The lines indented under a
classification (`a Stage is`) are its continuation, since a classification has
no children.

## The grammar

`state.pest` has one rule per SSF line form: top-level declarations, fields,
collection fields, classifications, uniqueness lines, containment sentences,
and `Rule:` lines. Each state line is parsed on its own, so one bad line never
hides another, and all errors come back together.

Why pest:

- the grammar is a readable file of its own, which the lead designer preferred
  over a hand-written parser;
- it is the most used option (about 99 million downloads in the 90 days before
  December 2026, updated November 2026) and needs no C toolchain;
- its built-in uppercase and lowercase letter rules give the case rule in any
  cased script with no extra code;
- actions, queries, and the composition language will bring nested
  expressions, which is where a grammar earns its keep.

How its weak points are handled:

| Weak point | Handling |
| --- | --- |
| Walking pest's untyped parse tree is long and can hide panics | Confined to `state.rs`, which converts the tree into typed data. A broken assumption becomes an internal-error diagnostic, never a panic. A no-panic test feeds random text through the entry point. |
| Keywords and field names are both lowercase words | The grammar's keyword rule requires a word boundary after each keyword. |
| pest's raw errors list expected rules | Never shown to users. Common mistakes get specific messages, with suggestions, in `errors.rs`. |
| Indentation in pest is hard to read | Not done in pest; the layout reader does it. |

## Unicode

- **Normalization.** The text is normalized (NFC) when it is read, so "É"
  written as one character and as "E" plus an accent are the same name. This
  needs the `unicode-normalization` crate.
- **Field names derived from types.** `an Item` gives the field `item` by
  lowercasing the first letter with Unicode's standard, locale-independent
  lowercasing. Azerbaijani expects "I" to lowercase to "ı", which this does
  not do; authors write the field name explicitly when it matters.

## Editor support

tree-sitter is for the editor, later, not the engine: it needs a C scanner for
indentation and a JavaScript grammar. When highlighting is added, its grammar
runs over the same `concepts/` test files in CI, so the two grammars cannot
drift apart unnoticed. Live checking calls the `spec` crate directly.

## How this was decided

The first proposal was a hand-written parser; the lead designer asked for a
grammar-based option instead. Advisor round 08
(`../advisors/08-code-guidelines-and-parser/`): GPT-6.2 Astra recommended pest
for line forms with a hand-written layout reader; Fable 5.2 recommended
hand-written matching for now, and pest once nested expressions arrive. Both
agreed the layout must be hand-written. The lead designer accepted pest plus
the layout reader on 2026-12-06.
