# Task: recovery step 4, the name resolver

The lead designer approved a redesign of error recovery:
`notes/engine/03-recovery.md`. Read it first (this task builds "Names: one
resolver, typed keys, failed bindings"), then `AGENTS.md`. Step 2 (line
repair) is done: an unrecognized line is `Unrecognized<T>` with its text and
the readings that disagreeing one-word edits would give. Step 3 (the block
structure) runs **at the same time in the main worktree** and owns
`layout.rs`, `state.rs`, `grammar.rs`, `hints.rs`, and `lib.rs`: change only
`crates/spec/src/check/`, `crates/spec/src/errors/checking.rs` (and its
siblings for checker messages), and tests.

Work in the worktree given in the message that sent you here, on its branch.

## What to build

1. **One resolver** (`check/resolve.rs`). Every name the checker looks up goes
   through it and gets `Found(..)`, `Failed(origin)`, or `Missing`. Only
   `Missing` produces an "unknown name" message (unknown subset set, unknown
   subset member, unknown containment member / subject / target, unknown
   `unique` field, and any other). No other code decides whether to report an
   unknown name.
2. **Typed keys.** Set names, member types, classification types, and
   singletons are concept-wide; qualifiers are keyed by their set; field
   names by their block (a block sees its set's fields and the fields of every
   subset it lies inside, computed once after stages are bound and used by
   every pass). A name in one namespace never silences another.
3. **Failed bindings, with their origin,** only from declarations that could
   not be kept:
   - an unrecognized line's readings (the disagreeing edits): derive what each
     reading would declare with the **same naming rules** as a valid
     declaration (set name and member type, subset qualifier on its set,
     classification type and stage values, field name), and enter those as
     failed;
   - a declaration the checker rejects (a missing singular, a reserved
     parameter name, a second set with the same member type, a subset of an
     unknown set, a repeated declaration's later blocks);
   - what a dropped block would have declared, including relationships: a
     broken classification on `Active Items` still links its stages to
     `Active Items`, so `unique tag` in `Ready Items` resolves through it;
   - a field whose type failed, in its block.
4. **Matching is exact** (names are already NFC). Delete the rejected-word
   list, the stems, the first-letter matching, and every place that consults
   them.
5. **Failures propagate.** A failed `Flags` makes `a set of Open Flags` a
   failed declaration, which makes `an Open Flag` a failed reference.
6. **Rejected blocks are still checked** for what does not depend on the
   rejected declaration (a field's own type, a `unique` line naming a field
   of the same block).

## Tests

- The design's cases as a table (located diagnostics): `a label Text !` with
  an unrelated `unique text` in the same block (both errors); the same
  spelling in two scopes (a failed `Draft` stage on `Notes` does not silence
  an unknown `Draft User`); `flags` propagation; the `Active Items` /
  `Ready Items` link; a rejected block with an independent bad field type.
- The mistakes test (`tests/mistakes.rs`): lower its baselines to the new
  numbers (today single 121, pair 2, schema 69). Step 3 also changes this file
  (its oracle and baselines); keep your edit to the three constants only.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No threads. No `unwrap`, `expect`, or
`panic` in library code. Deterministic output (no hash-map order in output).
Message wording in `errors/`. Use `~/.cargo/bin/cargo`. Do not commit, push,
or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass with
no warnings; the eleven examples read and check with no diagnostics.

## Report back

Files changed; test count; `crates/spec/src/check` line count before and after;
the mistakes test's numbers per category; any judgment calls.
