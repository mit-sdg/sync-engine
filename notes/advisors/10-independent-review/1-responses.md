# Independent review, round 1: responses

Fresh reviewers, commit `97dcd85`, brief `brief.md`. Saved verbatim.

---

## GPT-6.2 Astra

---

Reviewed `97dcd85` on `rust-engine`. All 143 tests passed. I ran the behavioral examples below through `spec::read` in a scratch harness, except for the stack-depth finding, which is from inspection. The repository was left unchanged.

1. **Bug — State nesting can exhaust the process stack.** `src/state.rs:32–41` constructs the entire indentation tree recursively before deciding which lines can own children. A `Rule: x` followed by progressively deeper `Rule: x` lines therefore consumes one stack frame per line, even though the first child already establishes unexpected indentation. Valid nested set fields also reach recursive checking and destruction. Make traversal stack-safe, including disposal of intermediate trees. **Risk:** medium, because changing only `nodes_at` leaves other recursive paths. **Saves:** prevents process termination.

2. **Bug — Set fields omit the warning for two meanings of the same field name.** At `src/check/fields.rs:149–167`, I declared `Ingredients` with `an Amount`, then `Recipes` with `a set of Ingredients with` containing another `an Amount`. The result had zero diagnostics. `notes/ssf/10-set-field-fields.md:220` calls for a warning because one amount belongs to the ingredient and the other to the recipe–ingredient pair. Compare against the element declaration even when it appears later, warn at the pair field, and retain both fields. **Risk:** low. **Saves:** catches a silent modeling mistake.

3. **Bug — Raw action and query text loses its source line.** `src/layout.rs:235–239,264–275` records the heading position and trims leading newlines. With `actions` on line 5, I placed `go ()` first on line 6 and then on line 7. Both readings returned identical `Text { text: "go ()", at: (5, 1) }`. A downstream reader cannot locate the action correctly in both files. Preserve the leading line offset or store the first retained line’s position. **Risk:** low, with a regression case for empty sections. **Saves:** correct downstream locations.

4. **Bug — A valid implicit field name cannot be used in composite uniqueness.** Under `a set of Notes with`, `a Set` and `a Title` create fields `set` and `title`, but `unique set and title` returns `UnrecognizedLine`. `src/concept.pest:44,58` uses the declaration’s keyword exclusion for references too. Parse an identifier in the field-reference position, where `set` is unambiguous. **Risk:** low if confined to references. **Saves:** restores an otherwise inexpressible constraint on these fields.

5. **Bug — Rejected-name bookkeeping hides an independent error.** I used `a set of People`, `a set of Accounts (People)`, then `a set of Notes with` containing `a set of People`. Only the first declaration reported `MissingSetSingular`. `People` is also a kept member type, so the final collection needs its own `MissingCollectionSingular`. `src/check/names.rs:52–76` filters rejected *singulars* against kept member types, but rejected declaration names bypass the filter at `src/check/types.rs:94`. Apply the filter to the complete rejected list after binding sets. **Risk:** low. **Saves:** one bookkeeping list and a second edit cycle.

6. **Bug — Two independent containment mistakes produce one diagnostic.** With `a set of Users` and `a Ghost User is Missing`, I got only `UnknownContainmentSubject`. At `src/check/containment.rs:57–75`, the set is already known, so the target can be checked independently. Validate both qualifiers before discarding the rule. **Risk:** low. **Saves:** a second edit cycle.

7. **Bug — A duplicate state section hides syntax errors.** `state` containing `a set of Items`, followed by another `state` containing `???`, produced only `DuplicateSection`. `src/lib.rs:66–68` reads only the first body. Parse subsequent state bodies for syntax diagnostics while retaining the first for the concept. **Risk:** low. **Saves:** surfaces the malformed line on the first read.

8. **Bug — Names admit fractions as digits.** A field `a value Score½` read cleanly. `src/concept.pest:59` accepts Unicode `NUMBER`, which includes fractions. The file format specifies digits. Use `DECIMAL_NUMBER`, with positive coverage for non-ASCII decimal digits. **Risk:** low, limited to previously accepted out-of-spec names. **Saves:** closes a grammar mismatch.

9. **Test — Remove identical mutation inputs before parsing.** Replaying the fixed generator in `tests/no_panic.rs:126–166` yielded **4,224 reads of 2,668 distinct inputs**. Keep the seed and every mutation, and use a per-example set to run each resulting source once. Keep the first case label for reproduction. **Risk:** low. **Saves:** 1,556 reads, or 37% of this mutation test. The full `no_panic` binary took 1.97 seconds locally.

10. **Test / delete — Consolidate integration targets and overlapping assertions.** Use one integration binary for the reader and checker modules, and keep `messages.rs` separate to preserve the documented snapshot-update command. That removes 11 links and repeated compilation of `tests/common/mod.rs`. Delete `tests/check_names.rs:191–196`, whose assertions are covered by `tests/sections.rs:203–215`. Fold the tab case into the indentation table at `tests/layout.rs:54` and assert `Declared::Written` there: the current `Items` existence check also passes when the declaration is lost because `[Item]` creates an implicit set. Add the missing failing case for nested collection elements: `a tags set of set of String` currently returns `UnrecognizedLine`. **Risk:** low. **Saves:** 11 binary targets and roughly 15 test lines before broader table consolidation.

11. **Simplify — Remove the paragraph accumulator.** `src/layout.rs:244–261` maintains both `current` and `paragraphs`, with two copies of the paragraph-flush operation. Split the line slice at blank lines, skip empty slices, join each paragraph’s texts with spaces, then join paragraphs with `\n\n`. **Risk:** low. **Saves:** about 10 lines.

**Verdict: NOT HAPPY.** The missing pair-field warning and the loss of action locations both affect otherwise valid concepts.

**Size estimate:** about **2,950–3,050 lines in `src`** after the fixes, and **2,700–2,850 lines in `tests`** with shared setup and table-driven cases. The clearest measured saving is the 1,556 redundant parses.

---

## Opus 5.5

# Review of commit 97dcd85 (`spec` crate)

I ran every input marked "ran" through `spec::read`, using a scratch project in `/tmp/review-opus/probe`. The full test suite passes: 143 tests.

## Ranked items

**1. Bug: a subset can declare itself as a stage of its own classification, and no error is given.**
- **Where:** `check/classifications.rs` 160–185 (`bind_stage`), when it is called from a subset block.
- **Input (ran):**
  ```
  a set of Published Items with
    a Visibility is Published or Hidden
  ```
- **Result:** no diagnostics. The schema turns `Published` into `Stage { classification: "Visibility" }`. Membership in `Published` is then decided by a field that only members of `Published` have, which is circular.
- **Proposal:** pass the block's own subset index into `collect_classification`. If a value equals that subset's qualifier, report it with the `SharedStageValue` kind or a new one.
- **Saves:** adds about 5 lines. **Risk:** low.

**2. Test speed: `no_panic.rs` takes 1.73 s of the 1.8 s test run.**
- **Where:** `no_panic.rs` 89 (2,000 random state files) and 136 (11 files × 3 mutations × 64 cases × 2 = 4,224 full reads).
- **Problem:** the time goes into the parser code that pest generates inside `spec` itself, which runs unoptimised in tests.
  - I measured `opt-level = 3` for the dependencies: no change (1.74 s).
  - Building `spec` itself at `opt-level = 1` brings the run down to 0.31 s, but rebuilding `spec` plus the tests then takes 6.2 s instead of 3.4 s. That is a net loss on every edit-and-test cycle.
- **Proposal:** cut the counts: 64 → 16 cases per mutation and 2,000 → 500 random files. Keep the seeds.
- **Saves:** about 1.3 s per run. **Risk:** fewer random cases. The mutations of the examples find the realistic failures, and those stay.

**3. Simplify: handle repeated declarations once, in `Names`.**
- **Where:** `classifications.rs` 13–49 (the `collected` HashMap keyed by `Scope` and the `declared` HashSet) and `fields.rs` 14–19 (the `scopes` HashSet). It is also the reason `Scope` derives `Hash`.
- **Problem:** two passes separately work out "the first block for this scope".
- **Proposal:** give each block a list of its declarations: `Block { scope, declarations: Vec<&Declaration> }`. When `bind_*` returns an existing scope, `names::collect` appends to that block instead of making a new one.
  - The fields pass uses `declarations[0]`.
  - The classification pass loops over all of a block's declarations with one `local` set.
  - The stage check uses `declarations[0]`.
- **Saves:** about 15 lines, one HashMap, two HashSets and the `Hash` derive. **Risk:** low; the existing repeated-declaration tests cover it.

**4. Simplify: replace `sets_without_singular`.**
- **Where:** `fields.rs` 21–28, the `Checker` field, and the parameter to `warnings::value_type`.
- **Problem:** the list only says which sets got their member type by dropping a final `s`. That can be read off the set itself: `set.name.strip_suffix('s') == Some(&set.member)`.
- **Saves:** about 12 lines, one field and one parameter.
- **Risk:** a single edge case changes. A set written with an explicit singular equal to the stem, such as `a set of Classes (Classe)`, would now also get the warning. That is harmless.

**5. Tests: one helper for diagnostic positions.**
- **Where:** about 45 manual `Position { … }` / `.at` assertions in `check_uniques`, `check_classifications`, `check_containment`, `state_lines` and `sections`, plus the `check_warnings` helper (lines 8–28).
- **Proposal:** add `located(&Reading) -> Vec<String>` to `common`, which renders each diagnostic as `"15:12 UniqueCollection"`. Each check becomes one `assert_eq!` against a literal array. That is also stronger: a stray extra diagnostic now fails the test.
- **Saves:** about 100 lines. **Risk:** none.

**6. Tests: four tests check the same repeated-declaration rule.**
- **Where:**
  - `check_names.rs` 101 and 133
  - `check_subsets.rs` 123
  - `check_classifications.rs` 335
- **Rule they share:** the repeated block contributes its classification, but its fields and `unique` lines are not checked.
- **Proposal:** one table over set, singleton and subset, which asserts the single duplicate kind, the first block's fields, and that the stage resolves.
- **Saves:** about 60 lines. **Risk:** none.

**7. Bug: a duplicate subset or singleton hides its own singular error.**
- **Where:** `names.rs` 150 and 210. Both return before the singular check.
- **Inputs (ran):**
  - `a set of Published Items` followed by `a set of Published Items (Item)` gives only `DuplicateSubset`.
  - `a Limits` followed by `a Limits (Limit)` gives only `DuplicateDeclaration`.
- **Why it matters:** the singular is on the declaration line itself and is a separate mistake; it is not part of the block that is skipped.
- **Proposal:** in `bind_singleton` and `bind_subset`, move the `singular` check above the duplicate check.
- **Saves:** 0 lines. **Risk:** none.

**8. Bug: a second section with the same name is never read.**
- **Where:** `layout.rs` 144 (`Layout::section` returns only the first match).
- **Input (ran):** a file with two `state` sections, the second containing `a Bad Bad Bad`. The only message is `DuplicateSection`. The second section's lines are not parsed and are not in the schema, so mistakes inside it are hidden.
- **Proposal:** either join the lines of all same-named sections, or note in `01-parsing.md` that the later copy is ignored.
- **Risk:** low.

**9. Tests: `layout.rs` has weak and overlapping tests.**
- **Where:** `layout.rs` 10–28 and 52–68.
- **Weak:** `indentation_must_be_whole_levels…` and `indentation_goes_one_level…` only check `contains`, so they still pass when extra diagnostics appear.
- **Overlapping:** the tab test and `indentation_allows_only_ascii_spaces` check the same rule.
- **Proposal:** one table of `(indent, expected kinds)` with exact equality.
- **Saves:** about 25 lines.

**10. Tests: two rules have no failing-case test.**
- **Continuation-line positions.** The rule that each name on a continuation line keeps its own line and column (`state.rs` 115–119) is untested. Positions are correct today (ran: a repeated `Draft` on the second continuation line is reported at 13:17), but replacing the `at` closure with `at(0)` would fail no test. A `concepts/bad` line such as `a Stage is` / `  Draft, Open,` / `  Ready, or Draft` would pin it.
- **Item 1.** It needs its own test.

**11. Tests: merging the 13 test binaries gains nothing measurable.**
- **Measured (scratch copy):**
  - Incremental rebuild: 0.67 s for 13 binaries against 0.83 s for one.
  - Run: no difference beyond `no_panic`.
- Merge only for tidiness, for example to drop the `#![allow(dead_code)]` in `common`. Not above the bar.

**Below the bar (for completeness):** deriving `Default` on `Schema` would save 8 lines in `check/mod.rs`.

## Verdict

**NOT HAPPY.** Items 1–7 should be done first: item 1 is a real acceptance bug, item 2 is most of the test time, and items 3–7 are small and safe.

**Size estimate:** `src` is already lean; it could go from about 2,990 to about 2,940 lines. `tests` could go from about 3,070 to about 2,650 lines, running in about 0.5 s instead of about 1.8 s, with no rule losing coverage.

## Design note

Two places in the recovery policy let a single mistake hide or multiply messages. I'm leaving them as notes because the policy is decided:

- **One missing singular gives four errors.** The input `a set of People` puts only the written word `People` on the rejected list. The later uses `an optional Featured Person`, `a Featured Person` and `a Featured Person is Big` then each report an error (ran: 1 real mistake, 4 errors). Adding the singular that the message itself suggests, `Person`, to the rejected list would remove the cascade.
- **Dropped declarations' blocks are never checked.** That covers a set without a singular and a subset of an unknown set. Independent mistakes inside the block, such as `a Big Bad Field` or `unique nothing`, are silent (ran).

## Housekeeping

- The repository is unchanged, with one exception: I mistakenly ran `touch` on `crates/spec/src/lib.rs`. It changed only the file's timestamp, not its content, and `git status` shows nothing for it.
- `git status` does show an untracked `notes/advisors/10-independent-review/1-responses.md`. It is not mine, and I did not read it.

---

## Fable 5.2

# Independent review of `spec` at 97dcd85

Every bug below was run through `spec::read` from a scratch crate in `/tmp/review-fable/`. The 143 tests pass. I also ran 30 one-line mutations of `src` against the tests on a scratch copy: 4 real gaps, listed in item 8.

I did not create or read the untracked `notes/advisors/10-independent-review/1-responses.md` that appeared during my session.

## Ranked items

**1. Bug: a line that fails to parse hides its block and causes follow-on errors**
- **Where:** `state.rs:17` and `state.rs:54`.
- **Problem:** When a line is unrecognized, the lines under it are never read, and the names it wrote are unknown to the checker. This breaks guideline 7 and "one bad line never hides another".
- **Input (ran):** `Flagging.concept` with the first `with` changed to `wiht` gives 3 errors: the real one plus two `UnknownSubsetSet` for `Open Flags` and `Dismissed Flags`.
- **Input (ran):** `a set of Notes wiht` / `  a Title !` never reports `a Title !`.
- **Input (ran):** `a title text` / `unique title` gives `UnrecognizedLine` plus `UnknownUniqueField`.
- **Proposal:** On a failed line, still read its children as member lines, and put the line's words on the existing `rejected` list; let `unique_line` consult that list too.
- **Cost:** about 15 lines added.
- **Risk:** low; it reuses the existing suppression.

**2. Bug: a second `state` section is never read**
- **Where:** `layout.rs:143` (`section` returns the first match).
- **Problem:** Mistakes in a duplicate section are hidden.
- **Input (ran):** two `state` sections, the second containing `???` and `a set of People`, give only `DuplicateSection`.
- **Proposal:** Append a repeated section's lines to the first one.
- **Risk:** low.

**3. Bug: one moved section gives two messages**
- **Where:** `layout.rs:213`.
- **Input (ran):** the order `state, purpose, principle, actions` gives `SectionOutOfOrder` for both `purpose` and `principle`.
- **Proposal:** Compare each section with the one just before it, not with all earlier ones.
- **Risk:** none.

**4. Bug: a stray indented line after the header gives two messages**
- **Where:** `layout.rs:173`.
- **Input (ran):** `concept X` followed by `    stray` gives `IndentationJump` plus `LineOutsideSection`.
- **Proposal:** Drop the indentation diagnostic when the line is outside any section.

**5. Bug: empty `Rule:` is accepted**
- **Where:** `concept.pest:47`.
- **Input (ran):** `Rule:` alone, at the top level or in a block, puts `""` in `schema.rules`.
- **Proposal:** Require at least one character of text.

**6. Bug (low): classifications under a duplicate set field are still reported**
- **Where:** `classifications.rs:53`.
- **Problem:** The fields pass skips the block of a duplicate set field, but the classification pass reads it aloud.
- **Input (ran):** two `a set of Parts with` blocks in one set, the second with `a Kind is A or C` and a repeated `a Name`, give `DuplicateField` plus `ClassificationValuesDiffer`, while the repeated `a Name` is silent.
- **Proposal:** Collect the nested block quietly when the field is a duplicate.

**7. Bugs (low, one line each)**
- **Keyword field names (ran):** `a Set` derives the field `set`, which `unique set and player` cannot name; it gives a generic `UnrecognizedLine`.
- **Circular stage (ran):** `a set of Pinned Notes with` / `  a Kind is Pinned or Loose` silently turns the plain subset into a stage of a classification that only its own members have.
- **Deep nesting (ran):** at about 2,700 levels, pest's stack guard fails a valid line and `grammar.rs:75` reports it as `UnrecognizedLine`. This needs a file of about 7 MB, so it is not a practical concern.
- **Top-level wrapped classification (ran):** `a Status is` with the values on the next line gets the generic hint, not "put it inside a set".

**8. Test: four rules whose breakage the tests miss**
- **Different values, superset direction:** deleting the length check at `classifications.rs:115` passes all tests. Add `Draft or Published` followed by `Draft, Published, or Archived`.
- **Odd-indentation recovery:** removing `.min(previous_depth + 1)` in `layout.rs` survives.
- **Tab recovery depth:** replacing `(width / 2).max(1)` with `1` survives.
- **Four-letter minimum for keyword hints:** removing it in `hints.rs` survives.
- **Also untested:** keyword word boundaries. `an android Device`, `an order Number` and `an island Name` all read correctly (ran), but no test pins this, and `01-parsing.md` names it as a pest weak point.

**9. Test: `no_panic.rs` is slow and mostly shallow**
- **Where:** `no_panic.rs:77`, `:88`, `:141`.
- **Measured:**

  | Test | Cases | Distinct kinds reached | Time |
  | --- | --- | --- | --- |
  | `random_state_lines` | 2,000 | 9 of 62 (3 from the checker); the last new kind appears at case 968 | about 0.7 s |
  | `random_files` | 300 | 10; saturates at case 32 | about 0.1 s |
  | `mutated_example` | 64 per mutation | 31 (27 at 16 cases) | about 1.8 s |

- **Problem:** 62% of the word mutations land on prose or action lines and produce no diagnostic at all.
- **Proposal:** Cut `random_files` to 50 and `random_state` to 300. Mutate words only on state-section lines, at 16 cases.
- **Proposal:** Assert invariants as well as "no `Internal`": positions inside the file, and diagnostics sorted. A 400-case run of the example mutations with those checks found no violation.
- **Saves:** about 1.5 s of a 2.1 s run.
- **Risk:** slightly fewer random inputs.

**10. Test: one binary instead of 13**
- **Measured:** after touching `src/lib.rs`, `cargo test --no-run` takes 3.6 s with 13 binaries and 1.0 s with one (`tests/all/main.rs` plus modules).
- **Saves:** about 2.5 s per edit cycle, and it removes `#![allow(dead_code)]` from `common`.
- **Risk:** none; all 143 tests pass unchanged.

**11. Test: move single-kind failing cases into `concepts/bad/` snapshots**
- **Problem:** 25 kinds are asserted only by `Kind` in Rust tests, so their position and wording are checked nowhere. Examples: `DuplicateDeclaration`, `DuplicateSubset`, `SharedStageValue`, `RepeatedUnique`, `SelfContainment`, `UnknownSubsetMember`.
- **Proposal:** Give each kind one line in a bad file; the snapshot pins kind, position, wording, order, and the absence of extra messages. Then delete the Rust tests that assert only `[Kind::X]`.
- **Examples to delete:** `a_field_type_takes_at_most_two_words`, `a_containment_subject_takes_at_most_one_qualifier`, `an_unnamed_collection_needs_a_singular_if_one_cannot_be_derived`, `fields_of_a_set_field_must_have_distinct_names`, and about 30 more.
- **Keep:** the tests that assert the recovered schema.
- **Saves:** about 400 to 500 lines of test code.

**12. Simplify: drop `sets_without_singular`**
- **Where:** `fields.rs:21-27`, `:43`, `:82`, `:180`; `warnings.rs:38-44`.
- **Problem:** A list of indexes is built and threaded through `Checker` for one warning.
- **Proposal:** In `warnings::value_type`, test `set.name.strip_suffix('s') == Some(&set.member)` instead.
- **Saves:** about 14 lines, one `Checker` field and one parameter.
- **Risk:** `a set of Classes (Classe)` would now warn like `a set of Classes`, which means the same thing.

**13. Simplify (small): mark repeated blocks once**
- **Where:** `fields.rs` (`scopes`), `classifications.rs` (`declared`, and the `local`/`inherited` name sets).
- **Problem:** Both passes re-derive "first block of this scope", and both re-derive duplicate field names; the two must agree.
- **Proposal:** Have `bind_*` set `Block.repeated`, and share one "is this name taken" helper.
- **Saves:** about 10 to 15 lines and two hash sets.

**14. Delete (trivial): a misleading comment and a redundant token**
- `nodes_at(&mut lines, 0)` in `state.rs` behaves the same with `1`, so the comment's stated reason for zero does not hold.
- `~ end` in `article` is redundant because `sp` always follows.

## Design notes (not counted)

- A named collection takes its words as written, so `a pinned set of Notes` beside `a set of Notes` silently becomes the opaque value type `Notes` (ran). A value type equal to a declared set's name deserves a warning.
- `notes/ssf/04-subsets.md` shows the accidental-subset warning for a field inside a block. That input gives the `UnknownSubsetMember` error instead (ran), without the `with`-block suggestion.
- `an Open Note is Closed`, between two stages of one classification, is accepted (ran); it forces `Open` to be empty.
- A one-value classification (`a Status is Draft`) is accepted (ran).

## Verdict: NOT HAPPY

Items 1 to 5 are user-visible, and item 1 breaks guideline 7 on a one-word typo in an example concept. Items 8 to 10 are cheap and should be done with them.

## Size estimate

- **`src`:** about 2,950 lines. It is already close to minimal; items 12 to 14 remove about 30 lines and the fix for item 1 adds about 15. I found no larger safe cut.
- **`tests`:** about 2,300 lines in one binary, with every kind pinned by position and wording, and a run of about 0.6 s.
