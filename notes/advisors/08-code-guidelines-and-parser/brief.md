# Advisory brief 8: code guidelines, and how to parse `.concept` files

This is a new question in the same conversation. The SSF background from the
earlier briefs still applies. Do not read any other file, run other commands,
or search. This is analysis only: do not edit, create, or delete any files,
and do not write code. Answer directly in your reply.

---

## Context

Implementation of the Rust engine is about to start. The first step is reading
`.concept` files and checking their state (SSF). The lead designer wants code
that is **human-readable, very simple, and minimal**, and would rather not
hand-write a parser if a robust option exists, preferably one where the
syntax is written as a grammar.

### The `.concept` file (decided)

```text
-- Publishing.concept

concept Publishing [Item]

purpose
  Let an item be prepared in private, made public, and later withdrawn.

principle
  Ari drafts a post; nobody else can see it. She publishes it, and it
  becomes visible, with the time it was published. Later she archives it.

state
  a set of Items with
    a Status is Draft, Published, or Archived

  a set of Published Items with
    a publishedAt Time

actions
  publish (item: Item)
    requires a draft; it becomes published, and publishedAt is now

queries
  _published () : many (item: Item, publishedAt: Time)
```

- A header `concept Name [Param, Param]`, then the sections `purpose`,
  `principle`, `state`, `actions`, and `queries`, in this fixed order. Only
  `queries` may be left out.
- A section keyword sits at the left margin, and its content is indented.
- Indentation is spaces only, two per level. A tab is an error.
- Comments run from `--` to the end of the line.
- Purpose and principle are free prose; blank lines separate paragraphs.
- Actions and queries are kept as raw text for now. Their syntax is not
  designed yet, and will be added to the same file format later.
- Names may use letters in any cased script (for example Azerbaijani or
  Russian). Types and sets start uppercase, fields lowercase.

### What the state section contains (SSF)

SSF is line-based, and indentation carries meaning: an indented line belongs
to the declaration above it. The line forms are:

- top-level declarations: `a set of X`, `a seq of X`, `an optional X`, `a X`,
  where X is a set (`Items`, `Categories (Category)`) or a subset
  (`Published Items`), optionally ending in `with`;
- fields: `a Title`, `a publishedAt Time`, `an optional Note`,
  `a unique Email`, `an optional unique Phone`;
- collection fields: `a set of Tags`, `an items seq of Item`, and a set field
  with its own indented fields (`a set of Parts with` / `an Amount`);
- classifications: `a Status is Draft, Published, or Archived`, which may wrap
  onto the next indented line;
- uniqueness lines: `unique item and voter`, `unique person, target, and
  kind`;
- containment sentences at the top level: `a Trusted User is Verified`;
- `Rule:` lines with free prose.

After parsing, a checking pass resolves names (plurals, explicit singulars,
parameters, value types), attaches stage fields to classification values,
checks subsets, containment, and uniqueness, and produces warnings (accidental
subsets, names close to other names). Errors are reported all at once, each
with a line, a column, a plain message, and a suggestion where possible.

Later, an editor should get syntax highlighting and, eventually, live
checking. A tree-sitter grammar was planned for highlighting.

## Question A: how should `.concept` files be parsed?

Options considered, with crate activity as of early December 2026:

| Option | What it is | Latest | Recent downloads (90 days) |
| --- | --- | --- | --- |
| **pest** | PEG grammar in a separate `.pest` file; a derive macro generates the parser. Has a stack (`PUSH`, `PEEK`, `POP`) that can be used for indentation. | 2.9.7 (Nov 2026) | ~99 million |
| **tree-sitter** | Grammar written in JavaScript, generated into a C parser with Rust bindings. Incremental, with error recovery; widely used by editors. Indentation needs an external scanner written in C. | 0.27.2 (Nov 2026) | ~27 million |
| **lalrpop** | LR(1) grammar in a `.lalrpop` file. Usually paired with a separate lexer (for example **logos**) that turns indentation into INDENT and DEDENT tokens. | 0.23.2 (Oct 2026) | ~17 million |
| **peg** (rust-peg) | PEG grammar written inside a Rust macro. Indentation is typically handled by pre-processing lines. | 0.8.6 (May 2026) | ~8 million |
| **chumsky** | Parser combinators written as Rust code (not a grammar file), known for good error recovery and messages. | 0.14.2 (Nov 2026) | ~6.5 million |
| **Hand-written** | A small line-and-indentation reader plus a matcher for each SSF line form. | — | — |

Things to weigh:

- readability of the grammar for someone who knows SSF but not the tool;
- handling indentation, and lines that wrap;
- the quality of error messages for people writing specs (SSF currently gives
  specific messages with suggestions, for example for near-miss keywords);
- whether one grammar can serve both the engine and the editor, or whether two
  would have to be kept in step;
- build and toolchain cost (for example a C compiler for tree-sitter);
- how the grammar will grow when actions, queries, and later a composition
  language are added;
- Unicode identifiers with a case rule.

## Question B: are these code guidelines right?

The proposed guidelines:

1. Plain Rust: structs, enums, and functions. No trait hierarchies, no clever
   generics, no macros of our own, no `unsafe`, no `async` in the core.
2. Owned data first: `String` and `Vec` rather than borrowed lifetimes, until
   a measurement shows something is slow. Performance work belongs in the
   engine, not the parser.
3. Few dependencies. A crate is added only with a written reason.
4. Small files and functions: one job per module; files short enough to read
   in one sitting (roughly under 300 lines); functions that fit on a screen.
5. Names from SSF: `Set`, `Subset`, `Field`, `Classification`, `Containment`,
   `Uniqueness`. No abbreviations.
6. Data separate from logic: parsed results are plain data with doc comments;
   checks are functions from data to results or errors.
7. Errors are values, never panics. Every error has a location, a message, and
   a suggestion where possible.
8. Comments say why, not what. Each module starts with a line or two and a
   link to the notes file it implements.
9. Tests use real `.concept` text, and each test is named after the rule it
   checks.
10. Default `rustfmt` and `clippy` settings, kept clean.
11. Watch the size: track the line count per crate, and treat growth as
    something to justify.

The planned starting layout is one Cargo workspace with one crate, `spec`,
which reads `.concept` files: lines, file sections, parsing state lines,
checking the whole concept, the output schema, and errors. Code generation,
storage, and the engine come later as separate crates.

---

## What to send back

1. **Question A:** your recommendation, with reasoning, and the main risks of
   your choice. Say how indentation and error messages would work with it.
2. **Question B:** for each guideline, keep, change (say how), or drop. Add any
   guideline you think is missing, especially ones that keep the code minimal
   and readable over time.
3. Anything about the starting layout you would change.

Keep the answer under about 700 words. Reply in your response; do not write
files.
