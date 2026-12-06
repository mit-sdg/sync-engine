# Advisor responses: code guidelines and parsing

Responses to `brief.md`, saved verbatim from each advisor's final reply.

---

## GPT-6.2 Astra

---

### A. Use pest for SSF syntax and a small Rust reader for layout

Keep the declaration forms together in one `.pest` grammar. Give the Rust reader the physical structure of the file: section boundaries, indentation, comments, and source locations. That lets a designer read the rule for `unique person, target, and kind` without first understanding a PEG indentation stack. Tree-sitter’s strongest advantage is sharing a parser with the editor. For this first release, pest avoids a C scanner and keeps the compiler’s handwritten work limited to layout and diagnostics.

The reader should retain the original text and byte spans, reject tabs, and require two spaces per indentation level. Blank and comment-only lines should leave indentation unchanged. Preserve paragraph breaks in prose and source ranges for raw actions and queries. In `state`, pass each declaration or field to the grammar with its source offsets intact. Treat a deeper line as a continuation only where the grammar permits one, such as an unfinished classification. A declaration ending in `with` opens a child block. The distinction matters when a malformed classification is followed by a valid field.

The main risk is poor recovery. A whole-file PEG failure can hide later errors, while an exposed list of expected grammar rules makes a poor diagnostic. Require each parsed unit to consume its entire input. On failure, report the offending span, suggest a correction when there is a clear near-match, and resume at the next sibling or section. Check independent declarations and suppress errors caused solely by an invalid declaration. Test that two unrelated mistakes produce two useful messages. Use Unicode case properties for initial letters and convert byte offsets to the documented column convention when displaying errors.

A later tree-sitter highlighter would introduce grammar drift. Give it the same corpus of valid and malformed `.concept` files. Live semantic checking can call `spec` directly. Revisit the parser choice if incremental parsing becomes a measured editor requirement.

### B. Guidelines

1. **Change.** Keep the core safe and synchronous. Prefer structs, enums, and functions. Allow a small trait or generic when it removes concrete duplication. The pest derive is a justified dependency macro.
2. **Change.** Own the parsed data. Borrow text locally where that simplifies a function. Measure parser performance if it affects editor responsiveness.
3. **Keep.** Record the dependency’s purpose briefly in the change that introduces it.
4. **Change.** Split modules by responsibility. Use length as a review prompt. Keep a complete grammar rule or diagnostic readable in one place.
5. **Keep.** Use SSF terms consistently, including in diagnostics and tests.
6. **Keep.** Separate source-located parsed declarations from the resolved schema. Parsing should preserve what the author wrote so checking can explain errors.
7. **Keep.** Malformed input must produce diagnostics without panicking. Return independent errors together in source order.
8. **Change.** Document decisions and surprising behavior. Link a module to a design note when that note explains a contract the code relies on.
9. **Keep.** Test real files through the public entry point. Include wrapped classifications, Unicode error columns, and recovery after malformed indentation.
10. **Keep.** Run standard formatting and lint checks. Document narrow exceptions where needed.
11. **Drop.** A line-count target rewards compressed code and penalizes clear diagnostics. Review growth by asking what language rule or user need each addition serves.

**Add one rule:** give each syntax decision one owner. The layout reader counts indentation, the grammar recognizes declarations, and the checker resolves names. Duplicating a rule to improve one error message invites disagreement on valid input.

### Starting layout

Keep one `spec` crate with one public read-and-check entry point. Keep parser-library types private so diagnostics, the resolved schema, and future editor clients can survive a parser change. Split crates when code generation or storage introduces an actual dependency boundary.

---

## Fable 5.2

## 1. Question A: a hand-written line reader, plus a matcher over words

**Recommendation.** Write two small layers by hand, and keep the grammar as a short document that the code quotes.

- **Line reader.** It turns text into lines with a number, an indent level and the text. It rejects tabs, odd indents and jumps of two levels, strips `--` comments, and splits the file into sections. Every option except tree-sitter needs this layer anyway, and it is the part grammars handle worst: free prose, raw action text, indentation.
- **State lines.** Each line is split into words (keyword, uppercase name, lowercase name, punctuation), then matched with Rust slice patterns. One match arm per SSF line form, each quoting its grammar line.

**Why not a generator, for now.**
- SSF has about ten line forms and no nesting inside a line. With pest, the grammar is short, but the code that walks its untyped tree is as long as the matcher, and it is where panics hide.
- Keywords are lowercase words, and so are field names (`an optional Time` against `a publishedAt Time`). Splitting into words first settles this; a scannerless PEG needs a boundary check on every keyword.
- The specific messages (near-miss keywords, suggestions) have to be written by hand under every option.

**Indentation.** The reader builds the tree by indent alone. Lines indented under a classification are its continuation, since a classification has no children.

**Errors.** Each line is parsed independently, so one bad line never hides another and all errors arrive at once. When no form matches, the matcher inspects the words: a word one edit from `optional`, a lowercase set name, children without `with`.

**Editor.** Keep tree-sitter for highlighting only, as a loose second grammar. Keep it in step by running it over the same test files in CI. Live checking should come from `spec` itself.

**Risks.**
- The grammar document can drift from the code. One test per form, named after it, is the guard.
- Actions, queries and the composition language may bring nested expressions. Then a generator earns its place; I would choose pest for line content only, never for indentation. The line reader stays, so the choice is confined to one module.
- Unicode: `char::is_uppercase` covers the case rule with no dependency, but two things need a decision.
  - Normalization: composed and decomposed `É` compare unequal.
  - Deriving a field name by lowercasing a type: Rust lowercases `I` to `i`, where Azerbaijani expects `ı`.

## 2. Question B

| # | Verdict | Change |
| --- | --- | --- |
| 1 | Keep | Standard derives are fine. |
| 2 | Keep | Positions are plain numbers, not borrowed slices. |
| 3 | Keep | Count transitive dependencies too. |
| 4 | Change | "One job per module" is the rule; 300 lines is a signal, not a limit. |
| 5 | Keep | Use the same words in code, notes and error messages. |
| 6 | Keep | Two data types: what was written (with positions) and the checked schema. Never mutate one into the other. |
| 7 | Change | Collect a list of errors, not the first. Give each a stable kind, so tests match the kind and not the wording. |
| 8 | Keep | Link to a named section, which survives edits. |
| 9 | Keep | Add expected-message files for bad specs, and a test that no input panics. |
| 10 | Change | Defaults plus a short deny list: `unwrap_used`, `expect_used`, `panic`. That is what enforces 7. |
| 11 | Change | Line count is a signal. As a target it rewards dense code; also track dependencies and public items. |

**Missing guidelines.**
- **Small public surface.** One entry function, taking text and returning the concept and the diagnostics. Everything else is private.
- **No I/O in the core.** Functions take text and return data, so tests, a command-line tool and an editor all call the same code.
- **Enums over flags.** The "how many" and "what kind" table from brief 2b becomes two enums, not booleans.
- **Deterministic output.** Declaration order everywhere; no hash-map iteration reaching output or errors.
- **Only decided syntax.** No code for undesigned features, no options, no `utils` module. Delete code; don't deprecate it.
- **Messages as product text.** All wording lives in the errors module, where it can be reviewed together.

## 3. Starting layout

- Keep one crate, with modules `lines`, `sections`, `state`, `check`, `schema`, `errors`.
- Keep file reading and printing out of `spec`; add a thin binary when one is needed.
- Put the `.concept` test files at the workspace root, so the tree-sitter grammar and later crates share them.
- Decide whether the schema is serialized for code generation. If so, that is the first dependency needing a written reason.
