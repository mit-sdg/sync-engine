# Task: the schema, and checking steps 1–3

You are implementing part of the checker in the `spec` crate of a Rust
workspace. Work only in this checkout:
`/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch `rust-engine`).

## Read first

1. `AGENTS.md`: commands and the 18 code guidelines. Follow them strictly.
2. `notes/engine/02-checking.md`: **the design you are implementing.** It
   defines the schema types exactly, the checker's modules, and every rule
   with examples.
3. The existing code in `crates/spec/src/` (about 1,300 lines): `lib.rs`,
   `written.rs` ("what was written", which you read from), `errors.rs`
   (where all messages live), and the tests in `crates/spec/tests/`.
4. `notes/ssf/` explains what each SSF form means, if a rule in the design is
   unclear. The design wins if they seem to disagree; tell me if they do.

## Scope

Implement:

- `crates/spec/src/schema.rs`: the schema types, exactly as in the design,
  with doc comments. Derive `Clone, Debug, PartialEq, Eq`.
- `crates/spec/src/check/mod.rs`: `pub fn check(concept: &Concept,
  diagnostics: &mut Vec<Diagnostic>) -> Schema`, running, in order: names,
  collecting classification types, subsets, field types.
- `crates/spec/src/check/names.rs`: step 1.
- `crates/spec/src/check/subsets.rs`: step 2.
- `crates/spec/src/check/fields.rs`: step 3 (classifications and fields).
- `lib.rs`: add `schema: Option<Schema>` to `Reading`, call `check` when
  there is a concept, and export the schema types.
- `errors.rs`: one `Kind` and one message function per new error. Messages
  are plain and specific, with a hint that says how to fix the line, in the
  style of the existing ones.
- Tests: `crates/spec/tests/check_names.rs`, `check_subsets.rs`,
  `check_fields.rs`. Each rule in steps 1–3 gets at least one case that
  passes and one that fails, through `spec::read`, matching on `Kind`. Also
  assert on the schema for the main cases (for example that `Published Items`
  is a `Stage` subset of `Items` with a `publishedAt` field).
- Make the existing example test also assert that each example's schema is
  present and that checking adds no diagnostics.
- Add one file `concepts/bad/check.concept` with several independent checking
  mistakes, and generate its `.expected` with
  `UPDATE_EXPECTED=1 ~/.cargo/bin/cargo test --test messages`. Review the
  wording before keeping it.

Out of scope (another worker does these next; do not start them):
step 4 (`unique` lines and containment) and step 5 (near-miss warnings). Do
not add placeholder code for them.

## Rules of the road

- Do not change the grammar, the layout reader, or `written.rs`, unless you
  find a bug; if so, fix it minimally and tell me.
- No new dependencies.
- Keep each module under about 300 lines; split by job if one grows past
  that.
- No `unwrap`, `expect`, or `panic` in library code. Tests may use them.
- Deterministic output: keep declaration order; don't let hash-map iteration
  order reach the schema or the diagnostics.
- Suppress cascades: one mistake, one message. For example, a field whose type
  failed to resolve should not also cause a "unknown field" error later.
- Comments say why. Do not reference doc files from code comments.
- `cargo` is not on `PATH`; use `~/.cargo/bin/cargo`.
- Do not commit, push, or edit anything under `notes/`.

## Done means

- `~/.cargo/bin/cargo test`, `~/.cargo/bin/cargo clippy --all-targets`, and
  `~/.cargo/bin/cargo fmt --check` all pass, with no warnings.
- All eleven concepts in `concepts/examples/` read and check with no
  diagnostics.

## Report back

When done, reply with: the files you added or changed, the number of tests,
the line count of each new module, every place you deviated from the design
or had to make a judgment call, and anything in the design that seemed wrong
or missing.
