# Code guidelines

The goal is code that is human-readable, very simple, and minimal. These
guidelines are also in the repository's `AGENTS.md`, so coding agents follow
them.

1. **Plain, safe, synchronous Rust:** structs, enums, and functions. A small
   trait or generic is allowed when it removes real duplication. Derive macros
   from dependencies are fine (pest's included). No `unsafe`, no `async` in the
   core.
2. **Own the parsed data.** Locations are plain numbers. Borrow text inside a
   function when that is simpler.
3. **Few dependencies.** Each new one comes with a written reason, and the
   count includes dependencies of dependencies.
4. **One job per module.** Around 300 lines is a signal to look again, not a
   limit. A whole grammar rule or diagnostic stays readable in one place.
5. **SSF's words everywhere:** in code, notes, error messages, and test names.
   `Set`, `Subset`, `Field`, `Classification`, `Containment`, `Uniqueness`; no
   abbreviations.
6. **Two kinds of data:** "what was written", with locations, and the checked
   schema. One is never mutated into the other.
7. **Errors are values.** They are collected in source order, never just the
   first one, and nothing panics. Each error has a stable kind, so tests match
   the kind rather than the wording. Errors caused only by an earlier bad line
   are suppressed.
8. **Few, short comments.** A doc comment says what the item is, and stops
   there: "A position in a `.concept` file.", not a list of every detail
   ("lines and columns start at 1, and columns count characters, not bytes").
   Code that explains itself gets no comment. A line comment says why, only
   where the reason is not obvious. Code does not point to doc files, unless
   the doc is the source of truth for what the code implements (for example
   `notes/ssf/` for what an SSF form means). Style guidelines are never cited
   from code. (Tightened by the lead designer on 2026-12-06.)
9. **Tests use real `.concept` text through the public entry point,**
   including files of expected messages for bad specs, a no-panic test, a test
   that two unrelated mistakes give two messages, and Unicode columns.
10. **Default `rustfmt` and `clippy`,** plus a short deny list for non-test
    code: `unwrap_used`, `expect_used`, `panic`.
11. **No line-count target.** Growth is reviewed by asking what rule or need
    each addition serves. Track the number of dependencies and public items.
12. **Each syntax rule has one owner:** the layout reader owns indentation, the
    grammar owns line forms, the checker owns names. A rule is never duplicated
    to improve one message.
13. **A small public surface:** one entry function that takes text and returns
    the concept and its diagnostics. Parser library types stay private.
14. **No input or output in the core:** text in, data out. Tests, a
    command-line tool, and an editor all call the same function.
15. **Enums over flags.** For example, a top-level declaration's "how many"
    and "what kind" are two enums, not booleans.
16. **Deterministic output:** declaration order everywhere; no hash-map
    iteration order reaching output or errors.
17. **Only decided syntax.** No code for features not yet designed, no
    options, no `utils` module. Unused code is deleted, not deprecated.
18. **Messages are product text.** All error and warning wording lives in one
    module, where it can be reviewed together.

## How these were decided

Proposed on 2026-12-05 as eleven guidelines, reviewed by GPT-6.2 Astra and
Fable 5.2 in advisor round 08
(`../advisors/08-code-guidelines-and-parser/`), and accepted with their
changes on 2026-12-06. The main changes: the line-count target became a
signal (both advisors), errors gained stable kinds and a clippy deny list
(Fable), and guidelines 12–18 were added (one owner per rule from Astra; the
rest from Fable). On 2026-12-06 the lead designer changed guideline 8: code
no longer links to notes, except to a source of truth.
