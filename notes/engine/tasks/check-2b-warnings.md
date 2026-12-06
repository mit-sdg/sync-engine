# Task: checking step 5, near-miss warnings

You are implementing one step of the checker in the `spec` crate of a Rust
workspace. Work only in your own checkout (your current directory), on its
own branch. Another worker is implementing step 4 at the same time in a
different checkout; keep to the files listed here so the two merge cleanly.

## Read first

1. `AGENTS.md`: commands and code guidelines. Follow them strictly.
2. `notes/engine/02-checking.md`: the design. **Your part is "Step 5: near
   misses (warnings)".** Also read "The schema" and "The checker".
3. The checker as it stands: `crates/spec/src/check/` (steps 1–3),
   `crates/spec/src/schema.rs`, `crates/spec/src/written.rs`, the `errors/`
   module, and `crates/spec/src/hints.rs`, which already has a
   one-letter-difference test (`one_edit_apart`) used for keyword hints.
4. `notes/ssf/04-subsets.md` ("Accidental subsets: a warning") and
   `notes/ssf/03-names.md` (plurals) explain the meaning, if the design is
   unclear.

## Scope

- New module `crates/spec/src/check/warnings.rs`, called from `check/mod.rs`
  as the last step. Keep the call to one line. Every diagnostic from this step
  is a `Severity::Warning`; none blocks anything.
- **Accidental subsets.** Warn when a subset's qualifier is another set's
  member type or a parameter (`a set of Recipe Ingredients` beside
  `a set of Recipes`, or beside `[Recipe]`). The hint offers both readings:
  the per-owner form (`a set of Recipes with` / `a set of Ingredients with` /
  `an Amount`), or one word for a new type (`RecipeIngredients`).
- **Keyword-like field names.** Warn when a field name is one letter from
  `optional`, `unique`, `with`, `set`, or `seq` (`an optinal Note` reads as a
  field named `optinal`). Suggest the keyword.
- **Value types close to known names.** Warn when a value type is one letter
  from a set's member type, a parameter, or a classification type (`a Catgory`
  beside `Category`). Separately, when a set's name starts with the value type
  minus its last letter and that set has no explicit singular (`a Category`
  beside `a set of Categories`), suggest `a set of Categories (Category)`.
  Each value type gets at most one warning.
- To reuse `one_edit_apart`, make it `pub(crate)` in `hints.rs`. Do not change
  its behavior.
- Warnings point at the name they are about (the qualifier, the field name,
  or the field that uses the value type).
- Messages: new `Kind`s at the end of the `Kind` enum, under a comment
  `// Checking: near misses`, and their message functions at the end of
  `errors/checking.rs` under the same comment.
- Tests: `crates/spec/tests/check_warnings.rs`, with a case that warns and a
  case that does not for every rule above, through `spec::read`, matching on
  `Kind` and `Severity`. Add a new file `concepts/bad/warnings.concept`,
  generate `warnings.expected` with
  `UPDATE_EXPECTED=1 ~/.cargo/bin/cargo test --test messages`, and review the
  wording.

Do not change any other checker module, except the one line in
`check/mod.rs` and the visibility of `one_edit_apart`. If you believe another
module has a bug, describe it in your report instead of fixing it.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. Keep `warnings.rs` under about 300
lines. No `unwrap`, `expect`, or `panic` in library code. Deterministic
output. No doc-file references in code comments. Use `~/.cargo/bin/cargo`. Do
not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `~/.cargo/bin/cargo clippy --all-targets`, and
`~/.cargo/bin/cargo fmt --check` pass with no warnings, and the eleven example
concepts still check with **no diagnostics at all, warnings included**. If an
example triggers a warning, decide whether the example or the rule is wrong
and say which in your report.

## Report back

The files changed, the test count, `warnings.rs`'s line count, and any
judgment calls or design gaps.
