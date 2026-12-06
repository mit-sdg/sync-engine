# Code review, round 2: the `spec` crate after round 1's changes

This is a follow-up to your round-1 review. As before, **you may read files in
the repository**, but must not edit, create, or delete any files, and must not
commit. Read-only commands (`cat`, `rg`, `wc`, `git log`, `git diff`) are fine;
running the tests is optional (`~/.cargo/bin/cargo test`, if it works for you).

Repository: `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon`, branch
`rust-engine`, commit `1c68566`. Round 1 reviewed `deb0d5e`.

## What changed since round 1

All three round-1 reviews are in `notes/advisors/09-code-review/1-responses.md`.
Most of what they proposed was applied in two tasks; each brief lists exactly
what was asked:

- `notes/engine/tasks/review-1a-reading.md` (commit `0b0b711`): the reading
  side. `lines.rs` and `sections.rs` became `layout.rs`; the grammar's wrapper
  rules are silent; a classification is a `FieldKind`; one error and one
  warning constructor; and bug fixes (modifier order, final `or`/`and`,
  wrapped classifications, the first-line jump, non-space indentation, the
  indented header, a malformed header hiding state errors, columns after
  normalization). The no-panic test now reaches the grammar and checker.
- `notes/engine/tasks/review-1b-checker.md` (commit `1c68566`): the checker.
  One index per block; "report once, keep what was written" instead of the
  rejected-name lists; one pass per block for fields, uniques, and field
  warnings; `subsets.rs` and `rules.rs` removed; and bug fixes (the explicit
  singular dropping a qualifier, irregular plurals of declared sets,
  classification type collisions, repeated uniques and containment sentences).

The design notes were updated to match: `notes/engine/01-parsing.md` and
`notes/engine/02-checking.md` (see "Recovery" near the top and "Order of
work" at the end).

`git diff deb0d5e 1c68566 -- crates` shows the whole change.

Size: `crates/spec/src` went from 3,266 to 2,969 lines (`check/` from 1,321 to
1,056). Tests went from 2,063 to 2,840 lines (83 to about 130 tests).

**Not in scope** (waiting for the lead designer): how `--` comments interact
with prose and `Rule:` text, and whether a stage of a classification declared
on a subset also inherits that subset's fields.

## What the lead designer wants

Unchanged: code that is **human-readable, very simple, and minimal**. The
shortest code that stays clear. Not clever, not dense. Fewer moving parts,
fewer types, less bookkeeping.

## What to look for

1. **Were the round-1 fixes done right?** Check the bugs you raised. Give a
   concrete input for anything still wrong.
2. **New bugs** introduced by the changes, especially by the recovery policy
   ("keep what was written"), the one-pass-per-block rewrite, the wrapped
   classification position table, and the indented-header handling in
   `layout.rs`. Also cascades (one mistake, two messages) and wrongly accepted
   or rejected input.
3. **What is still not simple.** Where the code is longer or more tangled than
   it needs to be: for example `check/fields.rs` (296 lines) and
   `check/names.rs` (254 lines) grew, and `layout.rs` has bookkeeping around
   the header.
4. **Tests.** The tests grew by about 780 lines. Which tests repeat each other
   or could be shorter, and what important rule is still untested?
5. Do not repeat round-1 items that were applied, unless they were applied
   wrongly. If a round-1 proposal of yours was **not** applied and you still
   think it matters, say so briefly.

## What to send back

A ranked list (most valuable first). For each item: **kind** (bug, simplify,
structure, test, delete), **where** (file and lines), **problem** (one or two
sentences), **proposal** (with a short sketch where it helps), **lines saved**
(for simplifications), and **risk**.

End with your **top five** in one line each, and whether you think a third
round would find enough to be worth it.

Keep it under about 1,200 words. Reply in your response; do not write files.
