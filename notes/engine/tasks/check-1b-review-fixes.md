# Task: review fixes for checking steps 1–3

Follow-up to `check-1-names-subsets-fields.md`, in the same checkout:
`/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch `rust-engine`).
Your previous work is committed as `73d2e2d`. The design,
`notes/engine/02-checking.md`, has been updated with these points; read its
"Entry point and public surface", step 2, step 3, and "Code layout notes"
sections first.

## Changes

1. **Reject a `with` block on a `seq` field.** Only set fields take one. New
   `Kind` and message, with a hint saying fields on a seq field are not
   available yet and an entry set (for example `a seq of Lines` with fields)
   is the way to record facts per position. Keep the field and its element
   type in the schema, without the block's fields, so no further errors
   follow.
2. **Reject an explicit singular on a subset declaration**
   (`a set of Published Items (Item)`) **and on a collection field with a
   written name** (`an items seq of Item (Item)`). New `Kind`s and messages;
   point at the singular. Otherwise check the line as if the singular were
   absent.
3. **Public surface.** Make `written` a public module like `schema`. Remove
   every type re-export from the crate root, including the `SchemaField`
   alias. The root exports only `read`, `Reading`, `Diagnostic`, `Kind`,
   `Position`, and `Severity`. Update the tests to use `spec::written::…` and
   `spec::schema::…`.
4. **Split `errors.rs` into a module folder:** `errors/mod.rs` (the types,
   `Kind`, `Hint`, `Display`, and the shared `error` helper),
   `errors/reading.rs` (messages for layout, sections, and state lines), and
   `errors/checking.rs` (messages for checking). Callers keep using
   `errors::some_message(...)`: re-export the message functions from
   `errors/mod.rs`, or call them through the submodules; pick whichever reads
   more simply, and be consistent.
5. **Resolve each subset declaration's parent once.** Today `Parents::bind`
   runs in both `classifications.rs` and `subsets.rs`, each with its own
   tracker. Bind every subset declaration once (for example in `names.rs` or
   at the start of `subsets.rs`), store the result per declaration, and have
   both steps read it. The goal is fewer moving parts and easier reading; if
   you see other places where the checker can say the same thing more simply,
   simplify them too, without changing behavior.

## Tests

- Add failing and passing cases for 1 and 2 to the existing checker tests.
- Add lines for 1 and 2 to `concepts/bad/check.concept`, regenerate
  `check.expected` with `UPDATE_EXPECTED=1 ~/.cargo/bin/cargo test --test messages`,
  and review the wording.
- Every existing test must still pass; only their `use` lines should change
  for item 3.

## Rules of the road

The same as before: follow `AGENTS.md`; no new dependencies; modules under
about 300 lines; no `unwrap`, `expect`, or `panic` in library code;
deterministic output; one mistake, one message; no doc-file references in
code comments; use `~/.cargo/bin/cargo`; do not commit, push, or edit
`notes/`.

## Done means

`~/.cargo/bin/cargo test`, `~/.cargo/bin/cargo clippy --all-targets`, and
`~/.cargo/bin/cargo fmt --check` pass with no warnings, and the eleven example
concepts still check with no diagnostics.

## Report back

The files changed, the test count, each module's line count, and any judgment
calls.
