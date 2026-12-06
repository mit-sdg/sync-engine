# Task: review round 8, fixes and simplification

Two fresh reviewers read the `spec` crate at `66e4f51` under the bar: every
mistake gets at least one message, valid files read correctly, the code stays
clean; extra messages after a mistake are fine. Reviews:
`notes/advisors/10-independent-review/8-responses.md`. Read `AGENTS.md` and
`notes/engine/03-recovery.md` ("Priority") first.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/spec/` and `concepts/` only.

## Bugs

1. **A classification's values are checked in every block** (both). In
   `check_block`, check every classification's own value list (repeated
   values, a single value), including blocks of rejected or repeated
   declarations, unrecognized lines, and duplicate fields, without
   registering discarded types or stages. Delete
   `check_rejected_classification` and the special `seq` path. Mistake kind
   `UnreadOwnerRepeatedValue` (Opus 1) replaces `SeqWithRepeatedValue`.
2. **A capitalized unknown heading imports its body** (Astra 2). In `state`, a
   column-one line starting with an uppercase letter stays in the section
   only in a continuation context (the previous state line is a
   classification head or continuation ending in ` is` or `,`); `Rule:` and
   lines starting with `a`, `an`, `unique`, `is`, `or`, `and` keep today's
   rule. Mistake kind: an unknown heading with a body after a complete
   declaration, in both cases; neither binds names.
3. **"Different values" lands on the earlier declaration** (Astra 3). Compare
   declarations of one classification type in source order for this
   message; schema list order is unchanged. Mistake kind: the same type with
   different values in two block kinds, both orders.
4. **A file indented with three spaces** (Opus 5) gets "first indented line"
   on every line. Keep a separate "an indented line was seen" flag: the first
   gets `IndentationUnit`, later lines `OddIndentation` against two. Mistake
   kind `WholeFileWidth` (three spaces per level): exactly one
   `IndentationUnit`.
5. **An indented section keyword in prose** (Opus design note): a line in
   purpose or principle whose text is exactly a section keyword gets one
   message at that line ("`state` is indented, so it reads as prose").
6. **Stale doc comment** in `report/diagnostic.rs` left from `Internal`
   (Opus 6).

## Simplify

7. **Drop the deferred stage problems** (Opus 2): append them directly.
8. **Rank-only ties in the structure search** (Opus 3): keep the first
   candidate when ranks tie; remove `Candidate` and the re-ranking; compare
   the exhaustive test by rank, not exact depths. Report any snapshot or
   mistakes-test change.
9. **Remove the intermediate `Form`** in `core/check/names.rs` (Astra 4).

## Tests

10. Include each diagnostic's `kind` in the snapshot test formatter (not in
    user-facing text) and refresh the snapshots (Astra 5).
11. Delete the duplicate `[1, 0, 1] → [1, 2, 3]` structure unit test (Astra
    6); add `a Open Post is Draft` to `warnings.concept` with no extra
    diagnostic (Astra 7); make the rejected-block test assert its
    `RepeatedClassificationValue` (Opus 7).
12. Merge the three structure tests in `tests/layout.rs` into the structure
    table (Opus 8); replace the eight "what recovery keeps" tests with one
    table of (bad state, equivalent clean state) pairs comparing whole
    schemas and requiring an error on the bad line (Opus 9).

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No threads. No `unwrap`, `expect`, or
`panic` in library code. Deterministic output. Use `~/.cargo/bin/cargo`. Do
not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, and
`fmt --check` pass with no warnings; the eleven examples read with no
diagnostics; their generated code still compiles.

## Report back

`crates/spec/src` and `crates/spec/tests` line counts before (4,331 and
3,932) and after; snapshot changes and why; judgment calls.
