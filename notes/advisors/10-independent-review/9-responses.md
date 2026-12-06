# Independent review, round 9: responses

Fresh reviewers, commit `b29b902`, brief `brief.md` (new error-handling bar). Saved verbatim.

---

## GPT-6.2 Astra

Reviewed `b29b902`. All 104 `spec` tests passed. I confirmed the four bugs below through `spec::read`. The repository was not modified, and the scratch build output was deleted. Paths below are relative to `crates/spec/`.

1. **Bug — a rejected declaration hides an independent classification error.** `src/core/check/classifications.rs:39–62`. The `BlockId::Local` filter skips both binding and validation. **Input run:**
   ```text
   a set of Notes with
     a Workflow is Draft or Done
   a set of Labels
   a set of Active Lables with
     a Workflow is Open or Closed
   ```
   Only `UnknownSubsetSet` appears. Correcting `Lables` to `Labels` reveals `ClassificationValuesDiffer` on the next line. Whether `Workflow` already has different values does not depend on resolving `Labels`. **Proposal:** compare definitions in rejected blocks against known classification types without exporting their declarations. **Mistake kind:** misspell a subset’s base and give a classification inside it values inconsistent with an existing definition; require errors on both lines. **Saves:** none. **Risk:** medium; rejected definitions must not become the reference for valid ones.

2. **Bug — a discarded set field can change an unrelated field’s type.** `src/core/check/classifications.rs:97–109`, `src/core/check/fields.rs:116–119,194–214`. This is the converse of item 1: classification binding descends into a set field before its element resolves. **Input run:**
   ```text
   a set of Teams with
     a set of People with
       a Mode is Dark or Light
     a Mode
   ```
   The missing singular drops `people` from `Teams.fields`, yet its child exports `Mode` globally. The surviving sibling becomes `Classification("Mode")` instead of `Value("Mode")`. **Proposal:** only export nested definitions through a retained set field; still validate discarded children locally. **Mistake kind:** remove the required singular from a set field containing a classification, with a reference to that type outside the block. **Saves:** none. **Risk:** medium; preserve forward references.

3. **Bug — a margin comment shifts raw action and query locations in valid files.** `src/core/layout.rs:228–230,390–410`. **Input run:** `actions\n  send ()\n-- explanation\n  cancel ()`. The returned text is `"send ()\ncancel ()"`; relative to `actions.at`, `cancel` is now one line early. Indenting the same comment returns `"send ()\n\ncancel ()"`, with the correct location. **Proposal:** keep a blank physical line for margin comments inside raw sections, just as for indented comments. Test both comment positions between two entries, not just before the first or after the last. **Saves:** none. **Risk:** low; leave prose paragraph handling unchanged.

4. **Bug — wrapped lists hide mistakes on separate physical lines.** `src/core/check/classifications.rs:115–140`, `src/core/check/stages.rs:28–45,69–74`. **Inputs run:** inside a set, `a Status is Draft,` / `  Draft, InReview,` / `  InReview, or Closed` reports only the repeated `Draft`. Likewise, after `a Status is Open or Closed`, `a Review is Pending, Open,` / `  Closed, or Deferred` reports only the shared `Open`. Both checkers save the first offending value for the *whole list*, before reporting can apply its one-error-per-line rule. **Proposal:** emit each offending occurrence and let `report` select by physical line. **Mistake kind:** repeat two distinct values, or reuse two existing stage names, on different continuation lines. **Saves:** removes first-offender bookkeeping. **Risk:** low.

5. **Test/runtime — prune impossible repairs, not random inputs.** `src/recover/line.rs:89–151`, `tests/no_panic.rs:65–93`. Once an edit leaves an invalid first word untouched, later edits cannot repair the line’s start. Also, inserting an article need only be tried at the start, and inserting `a` and `an` produces identical meanings. I tried both cuts in a scratch copy: all tests still passed, and the unchanged `no_panic` binary went from **110 ms to 69 ms median** over ten alternating runs. **Proposal:** keep the corpus and seed; keep the starter predicate with the grammar so it cannot quietly omit a future line form. **Saves:** about 37% of this test’s runtime. **Risk:** low with grammar coverage. I found no new reason to merge the integration binaries.

6. **Test — reuse the shadowing snapshot’s fixture.** `tests/check_warnings.rs:27–82`. The four-way ancestor test rebuilds the hierarchy but never inspects the warning; its schema assertion is identical whether an ancestor or a sibling owns `amount`. `concepts/bad/warnings.concept` already exercises the set, enclosing subsets, element subset, and non-shadowing sibling in one input. **Proposal:** keep the snapshot as the warning oracle; read that same fixture once to assert the element type and that all pair fields survive. **Saves:** roughly 35–45 test lines and several reads. **Risk:** low.

7. **Simplify — remove the intermediate `Step` type.** `src/recover/structure.rs:67–125,142–157`. Its only caller immediately takes its rank and calls `place` with the same parents and depth that `advance` just used. Return the updated parent vector and rank directly from `advance`. **Saves:** one type, one method, about ten lines. **Risk:** low; the exhaustive rank test remains unchanged.

**Verdict: NOT HAPPY.** In particular, items 1 and 2 show why checking a discarded block and exporting its names must be separate decisions.

**Size estimate:** about **4,100 source lines** and **3,800 test lines** without sacrificing clarity or coverage.

---

## Opus 5.5

I found one confirmed bug that needs fixing before I'd sign off, plus a few smaller items. All tests pass (`cargo test -p spec`, debug and release), and the repo is unchanged.

I confirmed bugs through a scratch crate that runs files through `spec::read`. I also ran 400k random files (two seeds) with overflow checks on: no panics, and every diagnostic position was inside its line. The scratch build output is deleted.

## Ranked list

**1. Bug: text outside any section sets the file's indentation width, and that hides independent mistakes**
- **Where:** `core/layout.rs`, `read` / `read_line`.
- **Problem:** `read_line` works out indentation for every line, including stray lines before the first section and the skipped body of an unknown heading. So such a line can fix the width for the whole file.
  - Every correctly indented 2-space line then gets `OddIndentation`.
  - Because a line keeps only one error, that hides the line's real mistake.
  - Lines are also read at the wrong depth, so a misplaced field can turn into a valid declaration with no message at all.
- **Input (ran):**
  ```
  concept Publishing
      Lets authors publish drafts.
  purpose / principle (2-space prose)
  state
    a set of Items wiht
      a Title
    a set of Notes with
      a Publshed Item
  ```
  - Without line 2: an unrecognized-line error for `wiht` and an unknown-subset error for `Publshed Item`.
  - With line 2: only `LineOutsideSection` plus `OddIndentation` on lines 8, 11 and 14. The `wiht` typo is hidden, and `a Publshed Item` silently becomes a top-level singleton-subset declaration.
  - Same result with a skipped body: `operational principle` followed by a 4-space paragraph.
  - The `layout.concept` snapshot already pins this: 12:1, 16:1 and 20:1 are correct 2-space lines that only get errors because of the stray `    stray text`.
- **Proposal:** lines whose section is `None` (before the first section, or while skipping) must not touch `indentation`. Treat them like prose but keep the `first` check, about 2 lines. Then refresh `layout.expected`; line 17 should become `IndentedTooFar`.
- **Mistake kind to add:** a stray line, indented with a width other than the file's, inserted after the header (and a second variant: an unknown heading with such a body). Expect only `LineOutsideSection` / `UnknownSection`, and an unchanged schema.
- **Risk:** low.

**2. Simplify: record field facts when indexing, and drop the inheritance check order**
- **Where:**
  - `check/fields.rs`, `check_fields` (the `order` sort, the `checked` vector and the deferred value-type loop) and the `bind_field` call in `check_block`;
  - `check/resolve.rs`, `bind_field` and `FieldSlot.checked`.
- **Problem:**
  - Blocks are sorted by ancestor count, and value types are put back into order afterwards. Both exist only so that `resolver.field` sees inherited fields after they are checked.
  - But "is it a collection" and "is it optional" are already known from what was written.
  - The current scheme also gives a cascade: a field whose type failed is never bound, so a `unique` line naming it gets `UnknownUniqueField`, worded as "outside this `unique` line's scope". Ran: `a Verifed User` / `unique verifedUser and title`.
- **Proposal:**
  - `index_fields` stores `FieldBinding { collection, optional: optional && !collection }`.
  - `check_fields` walks the blocks in order and handles each block's value types right away.
  - Drop the "blocks are checked after the blocks they inherit from" sentence in `02-checking.md`.
- **Saves:** about 25 lines and the ordering idea; also removes the cascade above.
- **Risk:** low. Duplicates still keep the first entry (`or_insert`).

**3. Bug (behaviour differs from the notes): lines under a broken opener that doesn't end in ` with`**
- **Where:** `wrap.rs` / `recover/line.rs` (`Unread { opens: text.ends_with(" with") }`) and `tree.rs` `Form::Unrecognized`.
- **Problem:** `01-parsing.md` says lines under an unrecognized line get "no indentation message" and are "read for syntax only". `03-recovery.md` says such a line is a leaf. The code follows 03.
  - So in `a set of Items:` / `a Title` / `a Body`, the fields are moved out with `IndentedTooFar` and become the top-level singletons `Title` and `Body`.
  - An unrelated `a Title` in another set then gets a false `SingletonFieldType`. Ran.
- **Proposal:** make the two notes agree. If 01 wins, an unread line may always take a block: drop `opens`, `Facts.ends_with` and the `opens` field in `Form::Unrecognized`. That is about 10 lines and fixes the phantom singletons.
- **Mistake kind to add:** punctuation glued to the opener's last word (`a set of Items:`, `a set of Items.`).
- **Risk:** medium. 03's reason ("never swallows the lines under it for free") is a real trade-off.

**4. Test: merge and delete stage tests**
- **Where:** `check_classifications.rs`.
- **Proposal:**
  - Merge `a_declared_stage_must_use_a_set` and `a_repeated_stage_declaration_must_also_use_a_set` into one table.
  - Delete `a_classification_with_one_value_warns_but_keeps_the_stage`. The `warnings` snapshot already proves the stage exists: line 62, `a Open Post is Draft`, gets no `UnknownContainmentTarget`.
- **Saves:** about 30 lines.
- **Risk:** none.

**5. Test: merge the two timing tests**
- **Where:** `state_structure.rs`, `many_misplaced_lines_read_quickly` and `deep_misplaced_lines_read_quickly`.
- **Problem:** both assert wall-clock times in debug builds (750 ms and 2 s), which can fail on a loaded CI machine.
- **Proposal:** keep one input and one generous limit; the random deep input already contains many misplaced lines. The schema checks in the first test are covered by `kept_schema`.
- **Saves:** about 30 lines.

**6. Test: a test that checks less than its name says**
- **Where:**
  - `state_lines.rs::names_normalize_to_nfc_and_columns_follow_the_original_text`;
  - `recover/line.rs::a_near_miss_heading_keeps_its_body`.
- **Problem:**
  - The first test's name promises columns, but it asserts none. Columns with combining marks are already pinned by the `state-lines` snapshot (lines 67–68). Rename it, or keep just the NFC field-name assert.
  - The second calls `layout::read` directly instead of `spec::read` (guideline 9), and repeats `State`/`principel` from `sections.concept`. Move its unique cases (`purpse`, `purpose Lets…`) into `sections.rs` and check them through `concept.purpose`.
- **Saves:** about 20 lines.

**7. Test: where the time goes**
- `mistakes.rs` is 2.3 s of about 3.1 s total in debug. `no_panic.rs` is already fast (0.11 s) and needs no change.
- The 4-space pass runs the indentation mistakes on all 16 files. Running it on two or three files that cover set fields, wraps and singletons would probably halve this test's time. Measure first.

**8. Small notes fixes**
- `02-checking.md` says two bad names in one containment "give two messages". The output gives one (ran: `a Trustd User is Verifed`), because of the one-error-per-line rule.
- The schema listing in `02-checking.md` doesn't match `schema.rs`: it omits `Stage.field` and shows `Set.member` as a `String`, but it is an `Option<String>`.

## Verdict

**Verdict: NOT HAPPY.** Item 1 must be fixed: one plausible stray line hides independent mistakes everywhere in the file. Item 3's notes conflict should be settled.

**Size estimate:**
- `src`: about 4,050 lines (from 4,190). Items 2 and 3 plus small cuts; the rest is already tight.
- `tests`: about 3,750 lines (from 3,910), with the same rules covered and the one missing failing case from item 1 added.

## Design notes
- `unique` inside a singleton subset's block (`an optional Featured Item with` / `a unique Note`) is accepted. The singleton rule's own reason ("nothing to compare") applies here too.
- An indented section keyword (`  state`) turns the whole next section into prose, so no mistake in it is reported. Reading it as the heading, with the `IndentedSection` message, would keep the state checked.
