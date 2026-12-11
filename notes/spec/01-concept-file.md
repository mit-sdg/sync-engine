# The `.concept` file

A `.concept` file holds one concept. The build checks that the file name
matches the concept name. The state section uses [SSF](../ssf/). See
[Actions and queries](02-actions-and-queries.md) for signatures and behavior
text.

## Example

```text
concept Publishing [Item]

purpose
  Let an item be prepared in private, made public, and later withdrawn.

principle
  Ari drafts a post; nobody else can see it. She publishes it, and it
  becomes visible, with the time it was published. Later she archives it.

state
  a set of Items with
    a Status that is Draft, Published, or Archived

  a set of Published Items with
    a publishedAt Time

actions
  publish(Item) : (publishedAt: Time)
    The draft becomes published.
    refuses NotADraft when the item is not a draft

queries
  published() : many (Item, publishedAt: Time)
```

## Rules

| Detail | Rule |
| --- | --- |
| Header | Write `concept Name` at the left margin. If the concept has parameters, list them in brackets as in `concept Publishing [Item]`. Explain their meaning in the purpose and principle. |
| Sections | Write `purpose`, `principle`, `state`, `actions`, and `queries` at the left margin, in that order. `queries` may be omitted. |
| Indentation | A level is any number of spaces or one tab, the same throughout the file. The first indented syntax line sets it. Mixing tabs and spaces, and partial levels, are errors in the parsed sections. |
| Comments | In syntax, `--` starts a comment through the end of the line. In prose, including behavior text and the text after `Rule:` or `refuses Code when`, `--` is part of the prose. Use a left-margin `--` line for a standalone comment. |
| Prose | Purpose and principle are plain text. The reader trims the lines, joins lines in a paragraph with spaces, and keeps paragraph breaks. |
| Names | Names use letters, marks, decimal digits, and underscores. Type and set names start with an uppercase letter. Field names start with a lowercase letter. |

## Why a dedicated file

One grammar gives diagnostics precise locations and lets editors highlight
the syntax and present structured edits. The section names and indentation
keep the file readable as plain text.

## Open

- The rules for initial letters depend on case. Support for names in scripts
  without letter case is open. See [Open questions](../open-questions.md).
