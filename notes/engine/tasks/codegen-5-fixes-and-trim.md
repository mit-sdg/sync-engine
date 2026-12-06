# Task: codegen and engine, round 2 fixes and trimming

Reviews: `notes/advisors/14-codegen-engine-review/2-responses.md` (Opus 5.5
and GPT-6.2 Astra at `b0a192a`). Read `AGENTS.md`,
`notes/engine/04-codegen.md`, `notes/engine/05-store.md`, then the reviews.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/codegen`, `crates/engine`,
`crates/examples-app`, their READMEs, and the snapshots; not `crates/spec`.

Both reviewers found the promise checks and rollback sound in their probes.
This round fixes the remaining bugs and **makes both crates smaller**:
target codegen about 2,150 lines and engine about 1,800 (from about 2,610 and
1,960, excluding tests).

## Bugs

1. **Containment on a set with no fields** (Astra 1): collect containment
   facts per declaration, not per Rust row type. Test adding a member that is
   not in the target, and leaving the target later; both fail at commit.
2. **A refused flow can publish its writes in another store** (Astra 2):
   exchanging two `&mut Flow` values must not let a refused flow's writes
   commit anywhere. Prefer making it impossible to compile; at least detect
   it and fault both flows. Do not bring back a second lifetime in
   concept-facing types (`Tx<'_>` stays). Add a test.
3. **Allocation from the wrong store** (Astra 3): fault with `WrongStore`; no
   reusable invalid sentinel reaches concept code.
4. **Name captures** (both): `Box` (a member or parameter) and a stage field
   named `edit` must generate code that compiles. Take collectors as
   `impl Fn(…) + 'static` instead of `Option<Box<…>>` (removes `Box` and the
   `CollectRow` alias), and bind fields to locals a concept name cannot
   produce. Add both to the compiled name fixture.
5. **One output shape** (Astra 5, Opus 4): one function produces the file the
   build writes, and the print command prints exactly that (with its
   `values` module noted), so a printed module is the real one. Remove the
   `marker` plumbing and the second `mod errors; mod input;` in `main.rs`.
6. **Ambiguous member names in faults** (Astra 6): when two members would
   print the same (`Users#1`), add what tells them apart.

## Less code, clearer generated code

7. **Formatting:** stop laying out generated Rust by hand (`format.rs`, the
   width checks in `facts.rs` and `state.rs`, the `chain` calls). Emit plain
   items; run `rustfmt` from the pinned toolchain on the generated file in
   the build helper and the print command when it is available, and on the
   snapshots in the snapshot test. No new crate dependency.
8. **Generic collection handles** (Opus 13): engine-side handles for set,
   seq, and pair fields, given the projections; codegen generates only the
   projections, the factory method, and pair lookups.
9. **`SingleSubset` shares `Single`'s logic** (Opus 7, Astra 8).
10. **Top-level seq order as a `Vec`** in memory (Opus 8), like field seqs.
    Spaced tags come back with persistence; one code comment says so.
11. **Engine slots:** one typed "replace and remember the old value" helper
    for rows and sequences (Astra 8); the engine adds `parent_member` itself
    when a subset is installed (Opus 12).
12. **Model:** `Option` and enums instead of empty-string sentinels and
    string comparisons (`storage() == "Table"`, `row_type() == "()"`)
    (Opus 10).
13. **Generated code:** bind a stage field only when it is used and by its own
    name, and drop the `#[allow(unused_variables)]` (Opus 3); name
    `State::new` locals after the fields and use field shorthand (Opus 11);
    remove `let _ = …get()` reads and `#[must_use]` on writes that can only
    return `true`, and decide `#[must_use]` explicitly, not from signature
    text (Opus 9).

**Keep** the stale-output manifest: an app that still includes a deleted
concept's file must fail to build.

## Tests

14. Add: a run-time test of a classification on a plain subset and on a
    singleton subset; a stage-scoped unique two levels deep; a refused flow
    that moves within a seq repeatedly, then a later move (restored order).

## Rules of the road

Follow `AGENTS.md` (few, short comments). No new dependencies. No threads.
No `unsafe`. No `unwrap`, `expect`, or `panic` in library code. Use
`~/.cargo/bin/cargo`. Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, `fmt --check`,
and `cargo doc --workspace --no-deps` pass with no warnings; snapshots
regenerated and reviewed.

## Report back

Line counts (codegen, engine, snapshots; excluding tests) before (about
2,610, 1,960, 2,180) and after; the generated Sessioning module in full;
judgment calls.
