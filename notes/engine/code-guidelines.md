# Code guidelines

Keep the engine simple enough to read and check. The repository's
`AGENTS.md` gives coding agents the same rules.

1. **Use plain, safe, synchronous Rust.** Prefer structs, enums, and
   functions. Use a small trait or generic when it removes real duplication.
   Derive macros are fine.
2. **Own the parsed data.** Use plain numbers for source locations. Borrow
   text inside a function when that is simpler.
3. **Keep dependencies few.** Count transitive dependencies and give each
   new direct dependency a written reason.
4. **Give each module one job.** Around 300 lines is a signal to look again.
   Keep a grammar rule or diagnostic readable in one place.
5. **Use SSF's words.** Use names such as `Set`, `Subset`, `Field`,
   `Classification`, and `Uniqueness` in code, notes, messages, and tests.
6. **Keep written and checked data separate.** The written concept retains
   source locations. The checker builds a schema from it.
7. **Treat errors as values.** Collect diagnostics in source order. Give
   each diagnostic a stable kind. Suppress errors caused only by an earlier
   mistake. Handle errors without panicking.
8. **Keep comments short.** A doc comment says what an item is. A line
   comment explains why when the code leaves the reason unclear. Link to
   notes from code only when the notes define the behavior it implements,
   as the SSF notes define the line forms.
9. **Test real `.concept` text through `concept::read`.** Match diagnostic
   kinds in rule tests. Use expected messages, check that independent
   mistakes are reported, and cover Unicode positions and arbitrary text.
10. **Use default `rustfmt` and `clippy`.** The non-test deny list covers
    `unwrap_used`, `expect_used`, and `panic`.
11. **Review growth by what it serves.** Ask which rule or need justifies
    each addition. Track dependency and public surface growth.
12. **Give each syntax rule one owner.** The layout reader owns indentation,
    the grammar owns line forms, and the checker owns names. Keep the rule
    in that layer when improving its diagnostics.
13. **Keep the public surface small.** A reader has one text entry point,
    such as `concept::read`. Parser library types stay private.
14. **Keep input and output at the boundary.** The concept core takes text
    and returns data. File and command-line wrappers handle input and output.
15. **Use enums for alternatives.** A declaration's count is an enum for
    one, optional, set, or seq.
16. **Keep output deterministic.** Use declaration and source order where
    applicable. Keep hash-map iteration order out of output and diagnostics.
17. **Implement only specified syntax.** Give modules specific
    responsibilities and delete unused code. Put helpers alongside the
    related behavior.
18. **Keep diagnostic wording together.** In `concept`, all error and
    warning wording lives in `report/messages`.
