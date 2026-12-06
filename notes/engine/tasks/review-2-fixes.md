# Task: review round 2 fixes

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`, commit `e3087cd` or later). Three reviewers read the `spec`
crate after round 1's changes; their reviews are in
`notes/advisors/09-code-review/2-responses.md`. This task applies the ones
chosen below. Read `AGENTS.md` first, then the reviews.

The structure is settled (one index per block, one pass per block, "report
once, keep what was written"). This task fixes the remaining bugs and makes
local simplifications. It should leave `crates/spec/src` smaller than today's
2,969 lines.

## Bugs

1. **Stage cascades** (all three reviewers). Today:
   - a repeated declaration whose block repeats a classification
     (`a set of Items with` / `a Status is Draft or Final`, written twice)
     gives `DuplicateDeclaration` plus one `SharedStageValue` per value;
   - a field written twice in one block (`a Status is …` twice) gives
     `DuplicateField` plus the same cascade;
   - one line sharing two values with another classification
     (`a Status is Open or Closed`, `a Phase is Open or Closed`) gives two
     `SharedStageValue` messages.

   Fix: in `classifications.rs`, keep a local list of the (set, field name)
   pairs already collected and skip a classification line whose pair is
   already there (its field gets its message elsewhere). Report at most one
   `SharedStageValue` per line, for the first shared value, and still bind the
   values that don't clash. Two differently named fields that share a value
   still get the error.

2. **Too much suppression by `rejected`** (Astra, Fable). Consult the list only
   when the lookup itself fails: in a two-word type (`a Trusted Item`), when
   the member's set is found but has no such subset, always report
   `UnknownSubsetMember`. And when a rejected declaration's member type is
   owned by a kept set (`a set of Items`, then `a set of Posts (Item)`), do not
   put the member type on the list.

3. **An indented header turns the checker off** (all three). Make the first
   non-blank line special in `read_lines`: if it has any leading whitespace,
   report it once with a new error `IndentedFirstLine` ("The first line starts
   at the left margin."; hint: "Move `concept …` to the left margin." when the
   line starts with `concept`), instead of the tab, odd-indentation, or jump
   messages, and read it at depth 0. Then the header is parsed normally and
   the concept is checked. Delete `indented_header`, `header_indent_reported`,
   and the scan of earlier diagnostics in `layout::read`.

4. **A byte-order mark breaks the header** (Fable). Strip one leading U+FEFF
   before reading lines; columns are counted without it.

5. **An unknown section's body joins the section above it** (Astra). After a
   valid `state`, a left-margin `appendix` with an indented `a set of Ghosts`
   adds Ghosts to the state. Every left-margin heading ends the current
   section. The lines under an unrecognized heading with no near-miss
   suggestion are skipped with no further messages; a near miss (`State`)
   still reads its body as that section.

6. **Classification messages point at the line, not the value** (Astra).
   `RepeatedClassificationValue` points at the repeated value, and
   `SharedStageValue` at the shared value, using each `Name`'s own position
   (which is right on continuation lines too). `StageDeclaration` keeps
   pointing at the subset declaration.

7. **Derived field names lose Unicode equivalence** (Astra). `a J̌` gives the
   field name `j` + combining caron, but `unique ǰ` normalizes to one
   character, so they don't match. Normalize (NFC) a derived field name after
   lowercasing its first letter and joining its words.

8. **Self-containment is accepted** (Fable). `a Trusted User is Trusted` says
   nothing. Report a new error, `SelfContainment`, and do not record it.

9. **Lines under a classification continuation** (Opus, Fable). Report them
   the same way as everywhere else: call `no_block` for each continuation
   line, so only the first nested line under each one is reported.

## Simplifications

10. **`check/names.rs`** (Opus, Fable). Replace the `(declaration, Option<Scope>)`
    tuple list with plain loops: first the sets (pushing a `Block` for each),
    then the implicit parameter sets, then singletons and subsets. Blocks then
    come with sets first, which is all `fields.rs` needs, so delete the
    partition into parents and subsets there. In `bind_set`, write the checks
    as early-return errors with the push at the end. In `bind_subset`, handle
    the missing parent first, then use the found index for the duplicate check
    and the push.

11. **`check/fields.rs`** (Opus, Fable).
    - Fold `Types` into `Checker` (`resolve` and `element` become its methods;
      they can stay in `types.rs` as an `impl Checker` block).
    - Record a `unique` modifier when its field is accepted, and keep only
      `Vec<&UniqueLine>` for after the loop. Delete `PendingUnique`. A block's
      uniques are then its modifiers in field order, followed by its lines in
      order; update the test that asserts the old interleaved order. When a
      line repeats a modifier, the line gets `RepeatedUnique`.
    - Move the body of the unique-line arm into `fn unique_line`, so the loop
      over lines is short.

12. **`check/classifications.rs`** (Fable). Check "a declared stage must use
    `a set of`" from the block side: after stages are bound, one loop over
    `Scope::Subset` blocks whose subset is now a `Stage` and whose count is not
    `Set`, reporting at the qualifier. `bind_stage` only converts or pushes,
    and `blocks` is no longer passed to `collect_block` and `bind_stage`.
    Delete the `schema.parameters.contains(name)` check in the collision rule:
    every parameter already has a set whose member is that parameter (keep the
    parameter test; it still passes).

13. **`errors/`** (Opus). Make the hint mandatory:
    `error(kind, at, message, hint: impl Into<String>)`, and the same for
    `warning` where every warning has a hint (otherwise keep an `Option` for
    warnings only). `internal` builds its own `Diagnostic`. Rename
    `errors/rules.rs` to `errors/uniqueness_and_containment.rs` ("rules" means
    `Rule:` lines in SSF).

14. **`layout.rs`** (Fable). Blank lines are filtered out before the state tree
    is built, so their depth is unused: drop the depth bookkeeping for blank
    lines and the stale comment about blocks.

15. **`lib.rs`** (Opus). The doc comment on `Reading::schema` says the schema
    is consistent only when there are no errors.

## Tests

- Merge `state_syntax.rs` into `state_lines.rs`; turn the "nothing is
  indented under …" tests into one table-driven test, and remove the overlap
  between the continuation-position tests and the column tests.
- Move the classification tests out of `check_subsets.rs` into a new
  `check_classifications.rs`; make the three collision tests one table.
- Make the two qualified-collection tests in `check_fields.rs` one table
  (Astra); keep the mismatch test separate.
- `no_panic.rs`: shrink `random_files_never_panic` to a few hundred cases; the
  other two reach the checker.
- Above the test that a stage inherits only its top-level set's fields, add a
  comment: this is today's behavior while the question is open, not a
  decision.
- A test for every bug above, named after the rule, including: each of the
  three cascade inputs in item 1; a repeated set, singleton, and subset whose
  second block repeats the first's classification; the over-suppression input
  in item 2; a two-space and a tab-indented header that are both parsed and
  checked; a BOM file; the `appendix` input; diagnostic positions for item 6
  on a continuation line; `a J̌` with `unique ǰ`; self-containment.
- Regenerate `.expected` files if wording or positions change, and review every
  change.

## Out of scope

- `--` comments in prose, and stage inheritance from a declaring subset (both
  waiting for the lead designer).
- `Count::Many(Collection)` in `written.rs`, and suppressing the second error
  when a subset declaration with an unknown set (`a set of Verified Usrs`) is
  later referenced: both considered and left as they are.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. Modules under about 300 lines. No
`unwrap`, `expect`, or `panic` in library code. Deterministic output. One
mistake, one message. No doc-file references in code comments. Use
`~/.cargo/bin/cargo`. Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass with
no warnings; the eleven examples read and check with no diagnostics.

## Report back

Files changed, test count, line counts of `crates/spec/src` and
`crates/spec/tests` before and after (2,969 and 2,840 today), any `.expected`
changes and why, and any judgment calls.
