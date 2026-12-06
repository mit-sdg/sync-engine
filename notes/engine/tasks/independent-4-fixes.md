# Task: independent review round 4 fixes

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`, commit `9f669fd` or later). Two fresh reviewers (GPT-6.2 Astra
and GPT-6.2 Sol) read the `spec` crate; their reviews are in
`notes/advisors/10-independent-review/4-responses.md`. Read `AGENTS.md` first,
then the reviews. The lead designer wants every plausible "one mistake, one
message" case fixed, and simplifications wherever behavior is kept.

## Bugs

1. **A misspelled `with` still cascades** (Astra 1). The block under an
   unrecognized line is read for syntax only, so names it introduces (the
   values of `a Status is Draft or Published` under
   `a set of Flagged Notes wiht`) never reach the rejected list, and later
   `a Draft Note` lines get errors. Put the words of every line under an
   unrecognized line (at any depth) on the rejected list too, for example by
   keeping the text of the whole discarded block in the `Unrecognized` value.
   Test with an unrelated unknown qualifier elsewhere, whose error must
   survive.
2. **Indentation recovery attaches a field to the wrong owner** (Astra 2).
   Two cases must both come out right:

   ```text
   a set of Notes with           a set of Notes with
       a set of Tags with            a set of Tags with   <- only this line jumped
         a Label                   a Title
       a Title
   ```

   On the left the whole block was shifted right: `title` belongs to `Notes`.
   On the right only the declaration jumped (the case fixed last round):
   `title` belongs to `Tags`. Rule, from positions only: after a jump, if the
   next line is at the jumped line's written depth, only the jumped line was
   shifted and the shift ends there; otherwise the shift continues for every
   line until one is shallower than the jumped line's written depth.
3. **A collection that fails still adds value types** (Astra 3, Sol 2).
   `a set of Produce with` / `a Title` (no singular) drops the field but lists
   `Title` in `value_types`, and a value type first used in the dropped block
   takes its near-miss warning from a kept field elsewhere. When a
   collection's element fails, still check its `with` block for errors, but
   leave its value types out of `value_types` and out of first-use warnings.
4. **The pair-field warning misses fields on a subset element** (Astra 4,
   Sol 3). With `a set of Chosen Ingredients with` / `an Amount`, a set field
   `a set of Chosen Ingredients with` / `an Amount` must warn. Carry the
   element's subset into the check, and compare against the fields of the
   subset, every subset it lies inside, and the set. A sibling subset with
   `an Amount` must not warn.
5. **A misspelled heading hides an order error** (Sol 4). Headings `purpose`,
   `state`, `principel`, `actions` report only `UnknownSection`; the
   recovered `principle` is also out of order. Check order using the
   recovered name.
6. **A repeated stage declaration hides a wrong count** (Sol 5). With a stage
   `Draft`, `a set of Draft Notes` then `a seq of Draft Notes` gives only
   `DuplicateSubset`. Check "a declared stage must use `a set of`" on every
   declaration of the block, not only the first.

## Simpler

7. **`state.rs` collection dispatch** (Astra 5). Match a collection field
   once, then its `collection` (about 10–15 lines).
8. **`fields.rs` unique-line buffer** (Sol 6). Walk the written fields, then
   walk `members` for `Member::Unique`; delete the buffer (about 8 lines).

## Tests

9. A failing case for every bug above (located diagnostics, and the schema
   where it matters: `title` on the right owner, `value_types` without
   `Title`).
10. A file with no header whose first line is `purpse`: `MissingHeader` and
    `UnknownSection` only, the purpose body kept (Astra 6, Sol 8).
11. Delete the weaker `a Title !` / `unique title` row (Astra 7); merge the
    unique-list syntax test into `unique_modifiers_are_recorded_before_unique_lines`
    (Sol 7); delete `an_empty_state_can_skip_unavailable_mutations` (Sol 9).
    In `no_panic.rs`, build a case's label only when an assertion fails.

## Declined

- A separate member line indented under a failed wrapped classification
  (Sol 1): several unusual mistakes at once.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No threads. No `unwrap`, `expect`, or
`panic` in library code. Deterministic output. One mistake, one message.
Message wording in `errors/`. Use `~/.cargo/bin/cargo`. Do not commit, push,
or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass with
no warnings; the eleven examples read and check with no diagnostics; every
`.expected` change reviewed.

## Report back

Files changed; test count; `crates/spec/src` and `crates/spec/tests` line
counts before and after (3,357 and 3,272 now); test run time; any judgment
calls.
