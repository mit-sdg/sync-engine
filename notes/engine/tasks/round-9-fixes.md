# Task: review round 9, the last fixes to the `spec` crate

Two fresh reviewers read the crate at `b29b902` under the bar: every mistake
gets at least one message, valid files read correctly, the code stays clean;
extra messages after a mistake are fine. Reviews:
`notes/advisors/10-independent-review/9-responses.md`. Read `AGENTS.md` and
`notes/engine/03-recovery.md` ("Priority") first. After this task the review
loop for this crate ends, so keep every change small and clear.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/spec/` and `concepts/` only.

## Bugs

1. **Text outside any section sets the indentation width** (Opus 1). Lines
   before the first section, and the skipped body of an unknown heading, must
   not set or check the file's indentation unit (keep the first-line check).
   Mistake kinds: a stray line with another width after the header, and an
   unknown heading with such a body; expect only `LineOutsideSection` /
   `UnknownSection` and an unchanged schema.
2. **A margin comment shifts raw action and query lines** (Astra 3), on a
   valid file: keep a blank line in raw text for a comment at the margin, as
   for an indented one. Test a comment between two entries at both positions.
3. **Lines under an unreadable line** (Opus 3). Decided: an unreadable line
   may always have lines under it (they are read for syntax only, with no
   indentation message), whatever its last word. Drop the `opens` guess for
   unreadable lines. Mistake kind: punctuation glued to an opener's last word
   (`a set of Items:`).
4. **Checking a classification inside a rejected or discarded block** (Astra
   1, 2). Separate checking from exporting: a classification in a block
   whose owner was rejected, or under a set field that was dropped, is still
   checked (its own values, and that its values agree with an existing
   definition of the same type), but it never registers its type, so it
   cannot change a sibling field's type or become the reference for a valid
   definition.
5. **One offender per list** (Astra 4): report every repeated value and every
   shared stage value, each at its own word; the one-error-per-line rule then
   picks per physical line.
6. **`unique` in a singleton subset's block** (Opus design note): the same
   rule as a singleton's own block (`UniqueSingletonField` /
   `UniqueSingletonLine`), since a singleton subset has at most one member.
7. **An indented section keyword** (Opus design note): read `  state` (a
   prose line that is exactly a section keyword) as that heading, with its
   `IndentedSection` message, so the section's content is still checked.

## Simplify

8. **Field facts when indexing** (Opus 2): `index_fields` records whether each
   field is a collection and optional from what was written; check blocks in
   order and handle value types right away; delete the ancestor-count sort and
   the deferred value-type loop. This also lets a `unique` line name a field
   whose type failed without an extra error.
9. **Repairs** (Astra 5): stop trying edits once the line's first word cannot
   start any form; insert an article only at the start, and only `a`.
10. **`Step`** (Astra 7): return the parents and rank from `advance` directly.

## Tests

11. Merge the two stage-declaration tests and delete the one-value-warning
    test (Opus 4); merge the two timing tests into one with a generous limit
    (Opus 5); fix or rename the two tests that check less than their names
    (Opus 6); reuse the shadowing snapshot's fixture (Astra 6). If the
    mistakes test's four-space pass can run on three files that cover set
    fields, wraps, and singletons without losing a failure it finds today,
    do that and report the time (Opus 7).

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No threads. No `unwrap`, `expect`, or
`panic` in library code. Deterministic output. Use `~/.cargo/bin/cargo`. Do
not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, and
`fmt --check` pass with no warnings; the eleven examples read with no
diagnostics; their generated code still compiles.

## Report back

`crates/spec/src` and `crates/spec/tests` line counts before (4,186 and
3,912) and after; test time; snapshot changes and why; judgment calls.
