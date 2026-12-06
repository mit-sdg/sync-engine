# Task: checking step 4, uniqueness and containment

You are implementing one step of the checker in the `spec` crate of a Rust
workspace. Work only in your own checkout (your current directory), on its
own branch. Another worker is implementing step 5 at the same time in a
different checkout; keep to the files listed here so the two merge cleanly.

## Read first

1. `AGENTS.md`: commands and code guidelines. Follow them strictly.
2. `notes/engine/02-checking.md`: the design. **Your part is "Step 4:
   uniqueness and containment".** Also read "The schema" and "The checker".
3. The checker as it stands: `crates/spec/src/check/` (steps 1–3),
   `crates/spec/src/schema.rs`, `crates/spec/src/written.rs`, and the
   `errors/` module. Steps 1–3 already resolve names, subsets, stages, and
   field types, and record `unique` modifiers.
4. `notes/ssf/07-uniqueness.md` and `notes/ssf/04-subsets.md` (the containment
   section) explain the rules' meaning, if the design is unclear.

## Scope

- New module `crates/spec/src/check/rules.rs`, called from `check/mod.rs`
  after the field step. Keep the call to one line.
- **`unique` lines.** For every block (sets, subsets including stages,
  singletons, and the `with` blocks of set fields):
  - every named field must be in the block's scope: the block's own fields,
    plus its set's fields when the block is a subset or stage; error
    otherwise, pointing at the name;
  - a `unique` line inside a singleton's own block is an error;
  - a warning (`Severity::Warning`) when a named field is optional, saying
    that members without that field never collide;
  - record each valid line as a `Unique` in the schema, in the block's
    `uniques` (for a set field's block, in the collection type's `uniques`);
  - a name that failed to resolve in an earlier step must not cause another
    error here.
- **Containment sentences** (`a Trusted User is Verified`):
  - the subject's two words must name a subset (plain, singleton, or stage) of
    the set whose member type is the second word; error otherwise;
  - the target must be the qualifier of a subset of the same set; error
    otherwise;
  - a warning when the subject is one word naming a set's member type
    (`a Grade is Released`), since it forces every member into the target;
  - a warning when two sentences make two subsets equal
    (`a Trusted User is Verified` and `a Verified User is Trusted`);
  - record each valid sentence as a `ContainmentRule` in the schema, in
    source order.
- Messages: new `Kind`s at the end of the `Kind` enum, under a comment
  `// Checking: uniqueness and containment`, and their message functions at
  the end of `errors/checking.rs` under the same comment.
- Tests: `crates/spec/tests/check_rules.rs`, with a passing and a failing case
  for every rule above, through `spec::read`, matching on `Kind` and checking
  the schema for valid cases. Add a new file `concepts/bad/rules.concept` with
  several independent mistakes, generate `rules.expected` with
  `UPDATE_EXPECTED=1 ~/.cargo/bin/cargo test --test messages`, and review the
  wording.

Do not change any other checker module, except the one line in
`check/mod.rs`. If you believe another module has a bug, describe it in your
report instead of fixing it.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. Keep `rules.rs` under about 300
lines. No `unwrap`, `expect`, or `panic` in library code. Deterministic
output. One mistake, one message. No doc-file references in code comments.
Use `~/.cargo/bin/cargo`. Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `~/.cargo/bin/cargo clippy --all-targets`, and
`~/.cargo/bin/cargo fmt --check` pass with no warnings, and the eleven example
concepts still check with no diagnostics (Vouching has a containment sentence
and Reviewing and Surveying have `unique` lines).

## Report back

The files changed, the test count, `rules.rs`'s line count, and any judgment
calls or design gaps.
