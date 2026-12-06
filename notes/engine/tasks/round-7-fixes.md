# Task: review round 7, fixes and simplification

Two fresh reviewers read the `spec` crate at `bf2c632` under the lead
designer's bar: **every mistake gets at least one message, valid files read
correctly, the code stays clean; extra messages after a mistake are fine.**
Their reviews are in `notes/advisors/10-independent-review/7-responses.md`.
Read `AGENTS.md`, `notes/engine/03-recovery.md` ("Priority"), then the
reviews.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/spec/`, `concepts/`, and the `spec` README; the
other crates only if a `spec` API change forces it.

## Bugs

1. **Stage order on a valid file** (Astra 1). `Schema::subsets` promises
   declared subsets, then undeclared stages in source order; stages declared
   on subsets come out after those declared on sets. Visit stage-producing
   lines in source order for the stage pass; assert the full list for
   Astra's input.
2. **A mistake inside a `seq` field's block goes unreported** (Astra 2). Check
   a classification's own value list (repeated values) in that block too,
   without registering its type or stages.
3. **A continuation line pulled to column one hides the rest of `state`**
   (Opus 1). In `state`, a column-one line that is not a heading and starts
   with an uppercase letter, `is`, `or`, or `and` stays in the section.
4. **In a four-space file, a reported first line fixes the unit at two**
   (Opus 2). A line whose indentation is reported (a tab, an odd width) does
   not set the unit; take it from the next indented line (halved if the
   reported line ends in `with`).
5. **The structure search: bounded and not too narrow** (Astra 3, Opus 10,
   Opus 5). Replace the cap "deepest written depth plus one" with a window
   per line: each line may be tried only within two levels of its own written
   depth (and at least depth one). This bounds the search for deep files and
   keeps the repair Astra found (`a labels set of Text with` and its block
   pulled to column one). Then drop the budget-doubling loop (call the search
   once, no budget). Keep the exhaustive comparison and the speed test; add a
   deep-file speed case (2,000 lines, up to 13 levels).
6. **A misleading singular hint** (Astra 4). Count a word as evidence for a
   missing singular only when the member lookup itself failed.
7. **A typo in the header stops all checking** (Opus design note). Repair
   `concept` with one edit, like section keywords, so `concpet Publishing`
   gives one error and checking continues.

## Simplify

8. **One block identity in the checker** (Astra 6, Opus 8): an index-based
   `BlockId`; remove `Scope` and the name mapping.
9. **Delete** the stray-`with` special case in `core/wrap.rs` (Opus 6), and
   `Internal` / `HeaderPart` (Opus 7): an unreachable header assumption is a
   `MalformedHeader`. (`Kind::Internal` leaves the public API.)
10. **Grammar probes** (Astra 5): make the three silent probe rules optional,
    so a mismatch builds no pest error.

## Tests

11. **Each error kind in one place** (Opus 9): keep failing cases in the
    `concepts/bad/` snapshots (position and wording); keep Rust unit tests
    only for schema shape and for what recovery keeps. Fold the four
    near-miss heading tests into one table. Delete `tests/examples.rs`; move
    its assertions into the mistakes test's control read of each example
    (Astra 7).
12. **Two new checks in `mistakes.rs`** (Opus 3, 4): no state line is lost
    (every written line number still appears in the mutated tree); and the
    indentation mistakes (`TooFar`, `Tab`, `TooLittle`, `ColumnOne`) also run
    on the four-space copy of each example. Add the mistake kinds from
    Astra's items 2 and 3.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No threads. No `unwrap`, `expect`, or
`panic` in library code. Deterministic output. Use `~/.cargo/bin/cargo`. Do
not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, and
`fmt --check` pass with no warnings; the eleven examples read with no
diagnostics; their generated code still compiles.

## Report back

`crates/spec/src` and `crates/spec/tests` line counts before (4,172 and
4,418) and after; test run time and the two speed cases; snapshot changes and
why; judgment calls.
