# Task: final review fixes in the `spec` crate

Two fresh reviewers (Opus 5.5 and GPT-6.2 Astra) read the crate at `8c4ac40`;
their reviews are in `notes/advisors/10-independent-review/5-responses.md`.
Read `AGENTS.md`, `notes/engine/03-recovery.md`, then the reviews. Change only
`crates/spec/`, `concepts/`, and `AGENTS.md` if a command changes (another
worker is changing `crates/codegen` and `crates/engine` at the same time).

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`).

## Decided rule change: two or four spaces per level

The lead designer decided (2026-12-06): indentation is **two or four spaces
per level, the same throughout the file, set by the file's first indented
line**, as in Python. A tab is still an error, and so is a line that is not a
whole number of levels. See `notes/spec/01-concept-file.md`. Implement it in
`core/layout.rs`; a file written with four spaces reads exactly like the same
file with two (same schema, no diagnostics). A first indented line of any
other width is reported once and the unit is two.

## Bugs

1. **A `unique` under a singleton** (Opus 1). The structure step treats it as
   a misplaced line, so the field is dropped and the message is false;
   `UniqueSingletonField` and `UniqueSingletonLine` never fire. Mark a line
   as misplaced only when a top-level form is inside a block or a member form
   is at the top level; let the checker give its own messages. Add failing
   cases for both kinds.
2. **A missing keyword cascades** (Opus 2). Widen the insertion rank of
   one-edit repairs: try inserting `a`, `an`, `of`, `is`, `or`, or `and`
   before each word (still ranked above removing a word), so `set of Items
   with` and `a set Items with` read as `a set of Items with`, and
   `a Status Draft, Published, or Archived` keeps its stages.
3. **The structure search slows down sharply with many mistakes** (Opus 4).
   Keep back-pointers (previous candidate, depth) instead of cloning each
   candidate's depth vector; same ordering of candidates, so the same result.
   Keep the budget. Add a test that a state section of about 800 lines with
   200 misplaced lines reads in well under a second in a debug build.
4. **Wraps** (Astra 2, 7). Try the complete classification before settling on
   a shorter head (`a Status` / `  is Draft or Published` is a valid wrap);
   try a one-edit repair of a continuation (`ro` → `or`) before settling on a
   shorter classification; check a continuation's indentation (one level too
   far is reported) before consuming it.
5. **A damaged explicit singular** (Astra 6). `a set of People (Person with`:
   inserting the missing `)` (or `(`) is a one-edit repair.
6. **A lost parent binding gives a false error on an inherited field**
   (Astra 5). With `a set of People` (no singular) holding `an Email`, a
   singleton subset of `Person` with `unique email` must not report `email`;
   `unique missing` still must. Explain the failed lookup through the
   candidate parent's fields without guessing a member type.
7. **An ambiguous singular hint** (Astra 8). Give the specific "`Person` is
   used below" hint only when exactly one set lacks a singular and exactly
   one undeclared member-type word is used; otherwise the general hint.

## Simpler

8. **Call recover directly** (Opus 6). Replace the function-pointer plumbing
   (`SupplyNames`, `RepairLine`, the parameters threaded through `layout`,
   `tree`, `check`) with direct calls to `recover` at the exact points where
   something failed. `core` then mentions recovery only at those points.
9. **Delete `fits_as_written`** (Opus 5): the search already returns the
   written reading at zero cost.
10. **Field-checking order** (Opus 7, Astra 10): build blocks in schema order
    in `bind_names`, check them in ancestor order, store results by index;
    delete `Scope::order` and the second sort. Put the rejected-container map
    on `Check` instead of building a second checker around it.
11. **Near-miss comparison** (Astra 11): compare borrowed character iterators
    instead of allocating two vectors per comparison.

## Tests

12. **The mistakes test's oracle** (Astra 3) must not let the reader decide
    which mutations are valid. Give each mutation kind an independent
    expectation: for example, a tab must give a `TabInIndentation` error and
    an unchanged schema; only kinds that can genuinely make valid text (a
    typo that becomes another field name) may produce no diagnostic, and then
    only where the test says so.
13. **New mutation kinds:** `MissingKeyword` (delete one `a`/`an`, `of`, or
    `is`); `FourSpaces` (the whole file written with four spaces: no
    diagnostics, same schema); `SplitWrap` (a classification split at every
    word boundary, valid; with its conjunction transposed in the
    continuation, one error). Add a wrapped classification to one example
    concept or a fixture so every kind runs on wraps.
14. **Tables** (Opus 8, Astra 11): fold the repair tests in
    `tests/state_lines.rs` into one table, keeping the tests that check a
    repaired word's position.
15. Lower the mistakes-test baselines to the new numbers and report them.

## Declined

None of the final review's items are declined, except moving the recovery
bookkeeping out of `core/check` to shrink it further (both reviewers advise
against it).

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No threads. No `unwrap`, `expect`, or
`panic` in library code. Deterministic output. Use `~/.cargo/bin/cargo`. Do
not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, and
`fmt --check` pass with no warnings; the eleven examples read with no
diagnostics.

## Report back

Files changed, test count, mistakes-test numbers, `crates/spec/src` line
count before (4,765) and after, the timing test's result, and judgment calls.
