# Task: review round 6, fixes and simplification under the new bar

Two fresh reviewers (Opus 5.5 and GPT-6.2 Astra) read the `spec` crate at
`66ba8e4` under the lead designer's new bar for error handling: **every
mistake gets at least one message and valid files read correctly; extra
messages after a mistake are acceptable; clean, easy code comes first.**
Their reviews are in `notes/advisors/10-independent-review/6-responses.md`.
Read `AGENTS.md`, `notes/engine/03-recovery.md` ("Priority"), then the
reviews.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/spec/`, `concepts/`, and the `spec` crate's
README; nothing in `crates/codegen`, `crates/engine`, or
`crates/examples-app` except what a changed `spec` API forces.

## Bugs

1. **The structure search slows down with `unique` lines** (Opus 1). Cap
   candidate depths at the deepest written depth plus one; then always keep
   scopes and delete the `Parents` mode (`Depth`, `by_depth`, `last_unique`).
   Add a `unique` line to each block of the speed test.
2. **Prose indentation** (Opus 3). The notes say purpose and principle get no
   indentation messages; the code gives them, and prose sets the file's unit.
   Follow the notes: no indentation checks and no unit from prose lines. Fix
   the test that asserts the opposite.
3. **A comment at the left margin between sections becomes prose** (Opus 4,
   Astra 4). A comment-only line at the left margin is a comment in every
   section; only indented prose and `Rule:` text keep `--`.
4. **A missing section hides another mistake** (Astra 1). Missing-section
   messages do not count toward the header line's one-error budget, and every
   missing section is reported.
5. **Indentation jumps in `actions` and `queries`** (Astra 2) are reported
   (only jumps and tabs/odd widths; no parsing of their content).
6. **Raw text keeps its own indentation** (Astra 3): strip one level of the
   section's indent, keep the rest as written (four-space files keep four).

## Simplify

7. **Remove the follow-on suppression machinery** (Opus 5, Astra 5). Line
   repair already prevents the cascades it was for (measured: turning it off
   changes one hand-written pair out of about 1,000 mutations). Delete
   `recover/names.rs`, `needs`/`declares`/`Key`/`MemberSpelling`/
   `UnboundMember` and related parts of `problem.rs`, the resolver's failed
   domains and unbound-parent logic, the fixpoint loop and the rejected
   container map, and `Unrecognized.readings` if nothing else needs it. A
   lookup that cannot resolve leaves the field unresolved (never an internal
   error). Keep: one error per line, and the "`Person` is used below" hint if
   it stays a small scan (about 10 lines); otherwise use the general hint.
8. **Wraps** (Opus 2): join a wrap only when the joined text parses as a
   classification; otherwise the head and its continuation lines are read on
   their own. Delete the per-prefix repair loop and what serves only it.
9. If `no_panic.rs` is still above about 0.2 s after 1 and 8, add the
   necessary-prefix check before invoking the grammar on a repair candidate
   (Astra 6).

Keep the ranked structure search (it lives in `recover/` and gives the right
reading for indentation mistakes); only simplify it as in 1.

## Tests

10. **The mistakes test, under the new bar** (Opus 7, Astra 7): for each
    mistake, at least one error at the edited line or its opener; the same
    schema for clear repairs; for pairs, an error at each edited line (nothing
    hidden). Drop the exact-count oracle, the relation sampling, the
    alternate-reading table, the exact-union comparison, and the baselines.
    Keep every mutation kind.
11. **Hint wording into a snapshot** (Opus 8): move the broken lines of
    `one_edit_repairs_keep_the_schema_and_explain_the_edit` into a
    `concepts/bad/repairs.concept`; delete what the snapshot and the mistakes
    test then cover.
12. Delete the tests of removed machinery (`check_recovery.rs` and the
    suppression tests), keeping one failing-case test for every rule that
    still exists. Refresh the `concepts/bad` snapshots and review each change:
    extra messages after a mistake are fine; a missing message is not.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No threads. No `unwrap`, `expect`, or
`panic` in library code. Deterministic output. Use `~/.cargo/bin/cargo`. Do
not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, and
`fmt --check` pass with no warnings; the eleven examples read with no
diagnostics; every example concept's generated code still compiles.

## Report back

`crates/spec/src` and `crates/spec/tests` line counts before (about 4,860 and
5,235) and after, per part (core, recover, report); test run time; snapshot
changes and why; judgment calls.
