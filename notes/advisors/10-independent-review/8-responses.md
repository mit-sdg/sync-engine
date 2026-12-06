# Independent review, round 8: responses

Fresh reviewers, commit `66e4f51`, brief `brief.md` (new error-handling bar). Saved verbatim.

---

## GPT-6.2 Astra

Reviewed `66e4f51`. All 110 `spec` tests passed. I reproduced the three bugs below through `spec::read` in a scratch project and removed its build output. Paths are relative to `crates/spec/`; the input snippets are state-section bodies.

1. **Bug — a rejected declaration hides an independent mistake in its classification.** `src/core/check/classifications.rs:52–58`, `src/core/check/fields.rs:119–123`. This reports only the unknown set name; correcting `Usrs` makes the previously silent repeated `Open` appear.
   ```text
     a set of Users
     a set of Active Usrs with
       a Status is Open, Closed, or Open
   ```
   The classification’s values can be checked without knowing which set owns it. Check each written classification list once during the field walk, including in discarded blocks, without registering discarded types or stages. That also removes the need to special-case a rejected `seq` for this check. **Mistake kind:** reject a block opener and repeat a value in a classification beneath it; require errors on both edited lines. **Saves:** one special case. **Risk:** low; retain the existing first-error priority on a line.

2. **Bug — a capitalized unknown heading imports its body into the schema.** `src/core/layout.rs:241–254`. With this input, the schema contains an `Appendix` singleton and a `Ghosts` set. The sole diagnostic suggests adding `a` before `Appendix`. With lowercase `appendix`, the unknown section and its body are correctly skipped.
   ```text
     a set of Notes
   Appendix
     a set of Ghosts
   ```
   An uppercase initial alone is not enough evidence of a state line. Preserve `Rule:` and displaced classification continuations, but require continuation context for a bare capitalized word. **Mistake kind:** insert an unknown heading and body after a complete state declaration; vary the heading’s initial case and assert that neither heading nor body binds names. **Saves:** none. **Risk:** medium; keep the column-one wrap cases.

3. **Bug — conflicting classification values are diagnosed on the earlier declaration.** `src/core/check/classifications.rs:52–58,128–140`. Here `ClassificationValuesDiffer` points to `Status` under `Settings`, saying it “already has different values,” although this is its first occurrence:
   ```text
     a Settings with
       a Status is Open or Closed
     a set of Orders with
       a Status is Draft or Sent
   ```
   The cause is checking set blocks before singleton blocks. Compare declarations of the same type in source order for diagnostic purposes; this need not change the order of the schema lists. **Mistake kind:** reuse a classification name with different values in two distinct block kinds; reverse the blocks and require the error on the second definition both ways. **Saves:** none. **Risk:** low if diagnostic order is kept separate from schema order.

4. **Simplify — remove the intermediate declaration `Form`.** `src/core/check/names.rs:16–66,81–143`. `Form::of` interprets declarations and looks up subset parents even on passes that only ask whether the declaration is a set or singleton. `bind` then matches the same four alternatives again. Partition declarations by written shape, bind sets, add implicit parameter sets, then bind singletons and subsets. Do the parent lookup in the subset branch that consumes it. **Saves:** one enum and roughly 30–45 lines. **Risk:** low; preserve order within each group.

5. **Test — pin the public diagnostic `Kind` in the existing snapshots.** `tests/messages.rs:17–24`, `src/report/diagnostic.rs:93–110`. The snapshots compare `Display`, which omits `kind`. Mapping `ClassificationValuesDiffer` to the wrong public kind would leave its snapshot green even though an editor matching on that kind would break. Include `d.kind` in the **test formatter**, not in user-facing messages. **Saves:** no separate suite of kind assertions. **Risk:** low; one mechanical snapshot refresh.

6. **Delete — one exact duplicate of a recovery test.** `src/recover/structure/tests.rs:137–175`. The hand-built `[1, 0, 1] → [1, 2, 3]` case already runs through `spec::read`: `SINGLETON_SET_FIELD` in `tests/mistakes.rs` plus `BlockToColumnOne` in `tests/mistakes/mutations.rs:371–388` creates precisely those depths and requires the entire original schema. Keep that stronger case and the independent exhaustive-search oracle. **Saves:** 39 lines. **Risk:** low.

7. **Test — exercise the “only” in the disjoint-stage warning.** `tests/check_containment.rs:44–60` discards diagnostics. It would pass if containment between stages of *different* classifications warned, because both rules would still be recorded. The existing `concepts/bad/warnings.concept` already defines both classifications on `Posts`: add `a Open Post is Draft` beside `a Open Post is Closed` and expect no additional diagnostic. **Saves:** no new fixture or test invocation. **Risk:** none.

I would keep the separate test binaries and the deterministic `no_panic.rs` corpus. `no_panic` took 0.10 s here versus 1.70 s for `mistakes`; I found no measured saving that justifies reducing its coverage.

**Verdict: NOT HAPPY.** The first three items affect what an author sees or what enters the recovered schema. Estimated clear size after consolidation: **about 4,250 lines in `src/` and 3,850 in `tests/`**, without weakening coverage.

---

## Opus 5.5

# Review of `spec` at 66e4f51: Opus 5.5

**Verdict: NOT HAPPY.** Items 1 and 5 are above the bar: one hides an independent mistake, and the other gives the wrong message on every line.

All tests pass at HEAD. In debug, `mistakes` takes 1.7–2.0 s, `state_structure` 0.26 s and `no_panic` 0.10 s; everything else is under 0.1 s. I ran every probe below through `spec::read` from a scratch crate, with the state lines starting at line 10. I also tested items 1–3 on a copy of the crate: each passes `cargo test`, and the three together pass `cargo clippy --all-targets`.

## Ranked items

**1. Bug: a classification's values are not checked inside a rejected block.**
- **Where:** `core/check/classifications.rs` (`classification`, `check_rejected_classification`) and `core/check/fields.rs:148`.
- **Problem:** repeated or single values are checked only when the block belongs to a set, subset or singleton (pass 2), or to a `seq` field. Blocks of a repeated declaration, a subset of an unknown set, an unrecognized line, or a duplicate field are never checked. The design says those blocks are "still checked for their own mistakes."
- **Input (ran):**
  ```
  a set of Items with
    a Title
  a set of Active Itmes with
    a Stage is Ready, Waiting, or Ready
  ```
  Only `12:19 Itmes is not a known set name` appears. With `Items` spelled correctly, `13:35 lists Ready more than once` appears. The same thing happens with a repeated `a set of Items with`.
- **Proposal:** in `check_block`, call `check_classification_list(type_name, values)` for every classification field. Delete `check_rejected_classification` and the `checked` branch in `classification()`.
- **Saves:** 14 lines net. Every test still passes, and the two probes now report the repeat.
- **Mistake kind to add:** `UnreadOwnerRepeatedValue`. For each classification line, add two junk words to its owner line (more than a one-edit repair can fix) and repeat the first value; expect `ErrorsOnEdits`. It catches every instance, because they all go through the `Local` block path. `SeqWithRepeatedValue` can then go.
- **Risk:** low.

**2. Simplify: drop the deferred stage problems.**
- **Where:** `classifications.rs`: the `stage_problems` `HashMap`, the per-field `problems` vector, and the parameter threaded through the recursive `classifications`.
- **Problem:** this bookkeeping only stops stage problems (shared value, own subset, cycle) from showing on a duplicate field. That line already gets one error.
- **Proposal:** append the stage problems to `self.problems` directly.
- **Saves:** about 22 lines, plus a `HashMap` and a parameter.
- **Result (ran):** only one snapshot line changes: `state-lines.expected` gains `16:5 SharedStageValue` on the continuation of a duplicate wrapped classification. That is an allowed extra message.
- **Risk:** low.

**3. Simplify: rank-only tie-breaking in the structure search.**
- **Where:** `recover/structure.rs` `choose` and `Candidate`.
- **Problem:** about 60 lines (`Candidate`, the `distances`/`depths` re-ranking, the sorted `frontier`) exist only to break ties between equal `Rank`s by comparing whole move and depth sequences. `03-recovery.md` asks for cost, then moved lines, then distance, and `Rank` already holds all three.
- **Proposal:** keep a `BTreeMap<Vec<Block>, Prefix { rank, path }>` (derive `Ord` on `Block`). Keep the first candidate when ranks tie. In `tests.rs`, compare the chosen depths' `score` with the exhaustive best `Rank`, not the exact depths.
- **Saves:** `structure.rs` goes from 247 to 189 lines, one type is gone, and there is no `HashMap` iteration left anywhere.
- **Result (ran):** all tests pass, including `mistakes`, the snapshots and `the_ranked_reading_chooses_the_block_tree`, with the same timing.
- **Risk:** medium. A different reading can win a true tie; nothing in the suites changed.

**4. Bug: the design note and the code disagree about repeated declarations.**
- **Where:** `02-checking.md` Step 1 says "A repeated declaration's block is read as part of the first declaration for classifications (so its stages exist)." The code makes no stages from that block, and `repeated_declarations_keep_the_first_block_and_check_the_rejected_block` asserts `classifications.is_empty()`.
- **Input (ran):** declare `Items` again with `a Status is Draft or Published` in the second block, then write `an optional Draft Item`. No stage `Draft` exists, so the missing-`set` stage error (`StageDeclaration`) never appears.
- **Proposal:** the code is the simpler choice, so change the note to match it. This needs a decision from the lead designer.
- **Risk:** none.

**5. Bug: a file indented with three spaces says "first indented line" on every line.**
- **Where:** `core/layout.rs` `read_line`. While `unit` is `None`, every line is treated as the first indented line.
- **Input (ran):** state and actions indented with 3 and 5 spaces. Lines 10–13 each get `The first indented line has 3/5 spaces.`
- **Proposal:** use a separate "an indented line has been seen" flag. The first such line gets `IndentationUnit`, and later lines get `OddIndentation(indent, 2)` while the unit is still unknown.
- **Mistake kind to add:** `WholeFileWidth`: re-indent the example with 3 spaces per level, and expect exactly one `IndentationUnit`.
- **Risk:** low.

**6. Bug: stale documentation.**
- **Where:** `report/diagnostic.rs`. The doc comment `/// A bug in this crate, never a mistake in the file.` was left behind when `Internal` was removed, so rustdoc now attaches it to `Kind::UnknownUniqueField`. `01-parsing.md`'s weak-points table still says a broken assumption becomes an internal-error diagnostic. The brief's `core/` line still mentions `needs` and `declares`.
- **Proposal:** delete the comment and fix both texts.
- **Saves:** 1 line.

**7. Test: a test named for checking the rejected block never checks it.**
- **Where:** `check_classifications.rs:361`.
- **Problem:** the test throws away the diagnostics (`let (schema, _)`), so it passes with bug 1 present.
- **Proposal:** make the rejected block's classification `Draft, Final, or Draft` and assert `RepeatedClassificationValue` on that line.

**8. Test: merge the structure tests in `layout.rs` into the structure table.**
- **Where:** `layout.rs`: `indentation_errors_recover_the_written_set_and_field_depths`, `moving_a_block_keeps_its_following_sibling` and `moving_a_set_field_preserves_its_block`.
- **Problem:** all three check which tree was chosen, through hand-picked schema fields. `state_structure.rs::the_ranked_reading_chooses_the_block_tree` already checks exactly that, as a table of depths.
- **Proposal:** make each case one `(name, written, depths)` row in that table.
- **Saves:** about 60 lines.
- **Risk:** none. The indentation-mistake mutations expect `Error`, not an unchanged schema, so this table is the only place structure choices are pinned.

**9. Test: one table for "what recovery keeps".**
- **Where:** about eight tests pin hand-picked schema parts after an error:
  - `name_errors_keep_the_first_valid_binding`
  - `subset_errors_keep_only_distinct_subsets_of_known_parents`
  - `field_errors_keep_only_resolved_fields_and_valid_modifiers`
  - `containment_recovery_keeps_only_resolved_distinct_rules`
  - `a_duplicate_subset_field_does_not_replace_the_classification_type`
  - `a_duplicate_field_still_registers_its_classification_type_and_stages`
  - `a_duplicate_set_fields_block_does_not_contribute_classifications`
  - the repeated-declarations test from item 7

  Together they are about 300 lines.
- **Proposal:** one table of `(bad state, equivalent clean state)` pairs. Assert that `schema(bad) == schema(clean)` and that the bad line has an error. Usually the clean state is just the file with the rejected line deleted. This is stronger, because it compares the whole schema instead of a few fields.
- **Saves:** about 150–200 lines.
- **Risk:** low.

**10. Test speed.**
- `no_panic.rs` takes 0.10 s in debug, so there is nothing to gain there.
- `mistakes` is the only slow test (1.7–2.0 s debug, 0.28 s release), and it already checks each mutation once.
- I have no new argument on the 13 binaries.
- The unit test in `recover/line.rs` calls `layout::read` directly, against guideline 9. Its cases can become rows in `sections.rs` through `spec::read`; that saves under 10 lines, so it is only worth doing when nearby code changes.

## Checked and fine

- **Determinism:** the remaining `HashMap`s never decide output order, and sorting is stable.
- **No panics:** every slice index and subtraction in `wrap.rs`, `structure.rs` and `layout.rs` is guarded.
- **Other probes:** comments, CRLF line endings, a repeated `state` section, four-space actions, containment duplicates and equal-subset warnings, and wrap edge cases all behave as the notes describe.

## Size estimate

- **`src`:** items 1–3 alone take it from about 4,330 to about 4,235 (−95, measured on the copy). About 4,100 looks reachable with the same clarity; the next place to look is the parallel `ProblemKind` and `Kind` enums.
- **`tests`:** items 8 and 9 take it from about 3,930 to about 3,650; about 3,500 with the mutations generalised in item 1.

**Design note:** a `state` heading indented by mistake is read as principle prose. The only message is "no `state` section" at 1:1, and the whole state section is lost (ran). One message at the line itself, for an indented line in prose that is exactly a section keyword, would point the author to the real mistake.

**Housekeeping:** my first test run used `--release` inside the repository, which created the git-ignored `target/release` directory. I deleted it straight away; `git status` is clean. The scratch build output in `/tmp/review-opus-r8` is deleted too.
