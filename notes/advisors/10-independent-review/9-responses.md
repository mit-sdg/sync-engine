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
