# The `.concept` file

A concept is written in a `.concept` file: one concept per file, named after
the concept (`Publishing.concept`). This decides the container. The state
section is SSF (see [../ssf/](../ssf/)); the syntax of actions and queries is
not designed yet.

## Example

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

## Rules

| Detail | Rule |
| --- | --- |
| Header | `concept Name [Param, Param]`. Parameters are in brackets, as the team already writes them. There is no separate place to describe parameters; purpose and principle explain them. |
| Sections | `purpose`, `principle`, `state`, `actions`, `queries`. Each keyword sits at the left margin; its content is indented below it. |
| Order | Fixed, in the order above, so every concept reads the same way. |
| Required | All sections except `queries`, which may be left out. |
| Indentation | Spaces only: two or four per level, the same throughout the file, set by the first indented line (decided 2026-12-06, as in Python: any consistent choice reads the same). A tab is an error, and so is a line that is not a whole number of levels. |
| Comments | `--` to the end of the line, in everything that is parsed: the header, section keywords, state lines, actions, and queries. Prose is kept exactly as written, so in purpose, principle, and the text after `Rule:`, `--` is ordinary text (`drafts -- privately`). |
| Prose | Purpose and principle are plain text. Blank lines separate paragraphs; nothing in them is interpreted. |
| Files | One concept per file; the file name matches the concept. |
| Names | Letters, digits, and `_`, in any cased script. Types and sets start uppercase; fields start lowercase. |
| Actions and queries | Signatures, refusals, and prose: [02-actions-and-queries.md](02-actions-and-queries.md). |

## Why a dedicated file

The previous format was Markdown with one fenced block per section. Every
section was labelled twice (a heading, then a fence of the same name), the
rules forbade any other Markdown, and editors could not highlight or check
the content inside fences well. A dedicated format has one grammar, precise
error locations, and can drive highlighting and a structured editor.

What is given up: a `.concept` file renders as plain text on GitHub, not as
formatted Markdown. Indentation and section keywords keep it readable.

## Open

- **Scripts without letter case** (Chinese, Arabic, and others). The rule that
  types start uppercase and fields lowercase does not work there. Names in
  cased scripts (Azerbaijani, Russian, German) are fine. See
  [../open-questions.md](../open-questions.md).

## How this was decided

Proposed with the first engine roadmap on 2026-12-05 and accepted by the lead
designer on 2026-12-06 ("concept structure looks good").
