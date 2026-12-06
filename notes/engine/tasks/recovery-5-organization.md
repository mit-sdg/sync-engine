# Task: recovery step 5, core / recover / report

Read `notes/engine/03-recovery.md` (especially "Code organization: core,
recover, report") and `AGENTS.md` first. Steps 1–4b are done: the mistakes
test (`tests/mistakes.rs`) measures recovery, and its baselines are single
29, pair 0, schema 16.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`).

## Why

The lead designer wants two things:

1. Someone who only wants to understand how valid SSF is read must be able to
   read `core/` alone, with no recovery or message-policy code in it.
2. What to do with errors and warnings must be a separate, replaceable choice
   (an editor shows everything with hints; an engine build stops at the first
   error; tests can look at raw problems).

And the crate grew to 4,846 lines while recovery was built in parallel steps,
with duplication between them. **This task must make it smaller.** Target:
under 4,000 lines in `crates/spec/src` (the grammar included). If you cannot
reach it without hurting clarity, stop where clarity would suffer and explain.

## The shape

```text
src/lib.rs          read(): core, with recover called on failures, then report
src/written.rs      what was written (public)
src/schema.rs       the checked schema (public)
src/core/           reads valid SSF; emits raw problems; no wording, no suppression
    layout.rs         lines, comments, indentation characters, header, sections
    grammar.rs        line forms (+ concept.pest)
    wrap.rs           wrapped classifications (a valid form, so core)
    tree.rs           blocks from consistent depths
    check/            names, classifications and stages, fields and types,
                      uniqueness, containment, near-miss warnings
src/recover/        runs only on failures
    line.rs           one-edit repairs of a broken line (and a near-miss heading)
    structure.rs      the depths with the fewest corrections
src/report/         raw problems -> diagnostics
    mod.rs            the policy: which problems to show
    messages/         wording and hints (today's errors/)
```

Adjust names if something reads better, but keep the three roles separate:
`core` never imports `recover` or `report` (it calls `recover` through a
narrow function, or `lib.rs` wires them); `report` never parses.

## The contract between core and report

Core emits **problems**, not diagnostics:

```rust
pub(crate) struct Problem {
    pub what: ProblemKind,      // one variant per kind, carrying its data (names)
    pub at: Position,
    pub needs: Vec<Key>,        // names it looked up and did not find
    pub declares: Vec<Key>,     // names the failed construct would have declared
}
```

`Key` is the typed name key the resolver uses today (concept-wide types,
qualifiers per set, fields per block). `ProblemKind` replaces both `Kind`'s
role inside the crate and the constructor functions in `errors/`: report maps
each variant to its message, hint, severity, and public `Kind` in one place.
The public `Diagnostic` and `Kind` stay as they are.

**The policy in report, in emission order:**

1. A problem whose `needs` are all failed names is dropped (an earlier
   failure explains it).
2. Every problem's `declares` become failed names, shown or not. This is how
   failure propagates: a failed `Flags` makes `a set of Open Flags` fail, which
   makes `an Open Flag` fail, with one message.
3. At most one error per line (the first in emission order); a line with an
   error keeps no warnings.
4. Sort by position.

This replaces the resolver's suppression (`Failed(origin)`): core lookups
answer found or not found, and the explanation of a missing name moves to the
policy. Initial failed names come from problems too: an unrecognized line's
problem declares what its disagreeing repairs would declare; a rejected
declaration's problem declares its names. Keep the typed keys and the exact
matching.

## Where today's code goes

- `layout.rs` → `core/layout.rs`; its near-miss heading recovery → `recover/line.rs`.
- `grammar.rs`, `concept.pest` → `core/`; the repair search in `hints.rs` and
  its glue in `grammar.rs` → `recover/line.rs`; hints that are not repairs
  (`Rule:` marker, modifier order, classification outside a set) → report's
  wording.
- `state.rs` → `core/tree.rs` (and its use of recover); `state/wrap.rs` →
  `core/wrap.rs`; `state/structure.rs` → `recover/structure.rs`, with its
  exhaustive test kept as a unit test.
- `check/` → `core/check/`, minus `resolve.rs`'s failure handling (to report)
  and any duplicate bookkeeping between `names.rs`, `stages.rs`, and
  `resolve.rs`.
- `errors/` → `report/messages/`.
- `lib.rs`: the one-error-per-line filter → report's policy.

Remove duplication you find (the parallel steps each built some of the same
machinery). Update `crates/spec/README.md`'s module map.

## Done means

- **No change in behavior:** every test passes, the `.expected` snapshots are
  unchanged, the mistakes test's numbers are unchanged or better, and the
  eleven examples read with no diagnostics.
- `~/.cargo/bin/cargo clippy --all-targets` and `fmt --check` are clean.
- `core/` reads on its own: no recovery branches, no message wording, no
  suppression.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No threads. No `unwrap`, `expect`, or
`panic` in library code. Use `~/.cargo/bin/cargo`. Do not commit, push, or
edit `notes/`.

## Report back

The new module tree with line counts per module and per role (core, recover,
report), the total before (4,846) and after, the mistakes-test numbers, what
duplication you removed, and anything you could not move cleanly.
