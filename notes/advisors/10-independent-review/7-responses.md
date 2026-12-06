# Independent review, round 7: responses

Fresh reviewers, commit `bf2c632`, brief `brief.md` (new error-handling bar). Saved verbatim.

---

## GPT-6.2 Astra

Reviewed `bf2c632`. All `cargo test -p spec --locked --offline` tests passed. I reproduced the four bugs below through `spec::read`. The repository is unchanged, and I removed the scratch build output. Paths below are relative to `crates/spec/`.

1. **Bug — a valid file returns stages out of source order.** `src/core/check/classifications.rs:23–41`, `src/core/check/names.rs:90–108`. `Schema::subsets` promises declared subsets first, then undeclared stages in source order. Stage creation instead visits every set before any subset. This input reads without diagnostics:
   ```text
   state
     a set of Flagged Notes with
       a Severity is Major or Minor
     a set of Notes with
       a Status is Open or Closed
   ```
   The result is `Flagged, Open, Closed, Major, Minor`; the promised order is `Flagged, Major, Minor, Open, Closed`. **Proposal:** visit the stage-producing lines in source order for the stage pass only. Keep classification type/value ordering unchanged. Assert the full qualifier list for this case. **Saves:** none; fixes public output. **Risk:** medium—retain tests for shared stage names and inheritance cycles.

2. **Bug — a `seq` field hides an independent classification mistake.** `src/core/check/classifications.rs:69–81`, `src/core/check/fields.rs:145–159,182–185`.
   ```text
   state
     a set of Teams with
       an items seq of Item with
         a Status is Open, Open, or Closed
   ```
   Only `SeqFieldBlock` appears. Changing `seq` to `set` exposes `RepeatedClassificationValue` on the following line. The duplicate needs no valid owner to diagnose. **Proposal:** separate checking a classification’s own value list from registering its type and stages. Check the former in rejected seq-field blocks without registering anything. **Mistake kind:** change a set field with a block to `seq`, and repeat a value in a classification inside it; require errors on both lines. **Saves:** none. **Risk:** low.

3. **Bug — the depth cap excludes the best repair of an intact block.** `src/recover/structure.rs:145–170`. Outdenting the last two lines of a valid singleton by two levels gives:
   ```text
   state
     a Settings with
   a labels set of Text with
     a unique Code
   ```
   The reader recovers `labels` but drops `code` and its uniqueness constraint. Written depths are `[1,0,1]`; the intended `[1,2,3]` moves one intact block, but `max(written) + 1` forbids depth 3 before scoring. **Proposal:** retain bounded search as an optimization, not an unconditional exclusion of deeper candidates. Add these facts to the exhaustive-search comparison. **Mistake kind:** shift a nested set field and its entire block left to column one; for an unambiguous parent, compare the recovered schema with the original. **Saves:** none. **Risk:** medium—keep the 1,000-line recovery timing test.

4. **Bug — the missing-singular hint can recommend a name already taken.** `src/report/mod.rs:31–50`, `src/core/check/types.rs:33–44`. Try `a set of People`, `a set of Users`, then `a set of Teams with` containing `a Verified User`. The hint recommends `a set of People (User)`, which creates a duplicate member type. It is `Verified`, not `User`, that failed lookup. **Proposal:** count a word as singular evidence only if the member lookup itself failed. **Mistake kind:** omit an irregular set’s singular and misspell or omit a qualifier on a field of another, known member type. **Saves:** none. **Risk:** low.

5. **Test speed — keep the entire no-panic corpus; avoid constructing discarded pest errors.** `src/core/concept.pest:14,17,37`. In a scratch copy I made the complete expression in each of the three silent probe rules optional: `_{ (SOI ~ … ~ EOI)? }`. A mismatch yields no pair, which the existing `.next()?` already treats as no reading. The full suite passed unchanged. Across six alternating runs per binary, median `no_panic` process time fell from **165 ms to 109 ms**, with identical seeds, inputs and batches. **Saves:** about 56 ms here, no test coverage. **Risk:** low; comment that these are probes, not validators whose `Ok` alone means a match.

6. **Simplify — give each block one identity.** `src/core/check/names.rs:10–22,121–145`, `src/core/check/resolve.rs:7–13`. A bound block stores both `Scope` and `BlockId`; construction translates schema indices back into cloned names. Use one copyable ID: set index, singleton index, subset with its set index, or local line. Use schema names when producing output. **Saves:** one enum, one field per block, the conversion match and repeated string clones. **Risk:** medium; retain inherited-field and pair-shadowing tests.

7. **Delete — read the clean examples once.** `tests/examples.rs:7–30`, `tests/mistakes.rs:127–137,155–168`. The mutation suite already reads every unmodified example and requires clean diagnostics, a concept and a schema. Move the fixture-count, filename and schema-name assertions into that existing control read, then delete `examples.rs`. **Saves:** roughly 20 net lines, one test binary and eleven redundant reads. **Risk:** low. I would otherwise keep the separate binaries; this deletion removes duplicate work, not just a binary boundary.

**Verdict: NOT HAPPY** — the valid-file ordering error and the missed independent diagnostic warrant fixes first.

**Size estimate:** about 4,050–4,100 lines of `src` and 4,250–4,350 lines of `tests`, retaining the recovery oracle, mutation corpus and snapshots.

---

## Opus 5.5

# Independent review of `spec` at bf2c632 (Opus 5.5)

I found two real bugs, both above the bar, so the verdict is NOT HAPPY. Each item below was run in `/tmp/review-opus-r7/`: a probe crate, a scratch copy of the crate, and copies of `tests/mistakes.rs` with one change each. I didn't touch the repo. The untracked `notes/advisors/10-independent-review/7-responses.md` isn't mine, and I didn't read it.

### 1. bug: a continuation line pulled to column one hides the rest of `state`
- **Where:** `core/layout.rs:202-206`. In `state`, a column-one line only stays in the section if it starts with `a`, `an`, `unique` or `Rule:`.
- **Problem:** a wrapped-classification continuation pulled to column one (`Draft, Published, or Archived`) is read as an unknown heading. The rest of the state section is then skipped as that heading's body. Later mistakes are never reported, and their declarations drop out of the schema.
- **Input (ran):** `a set of Items with` / `  a Status is` / `Draft, Published, or Archived` (column one), followed by `a set of Published Items with` containing `a Big Red Thing`. The output is only `UnrecognizedLine` and `UnknownSection`; the `FieldTypeWordCount` is missing, and the schema has 2 named items instead of all of them.
- **Mistake kind:** `ColumnOne` on a `WrappedContinuation` line. `mutations.rs` already generates it, but the test passes because the oracle only asks for one error at the line.
- **Proposal:** in `state`, also keep a column-one line that `heading()` doesn't recognize when it starts with an uppercase letter, `is`, `or` or `and`. Section keywords are lowercase, so nothing clashes. About 2 lines.
- **Risk:** low.

### 2. bug: in a 4-space file, a bad first state line locks the indentation unit at 2
- **Where:** `core/layout.rs:62`. When the first indented line has a tab, or a width other than 2 or 4, `get_or_insert` fixes the unit at 2.
- **Problem:** every correct 4-space line after it is read at double depth. The result is false `IndentedTooFar` errors whose hints, if followed, break correct lines; a wrong "two spaces per level" hint; false checker errors (`UnknownSubsetMember`, `UnknownContainmentTarget`); and a changed schema.
- **Input (ran):** the 4-space version of each example, with the first state line indented by a tab or by 5 spaces. 9 of the 11 examples and all 4 fixtures fail: up to 11 errors, and the schema changes even for the 1-space `TooFar`, which the test expects to be a `Repair`. A first line of 3 or 5 spaces gives the same result.
- **Mistake kind:** `TooFar` and `Tab` on the first state line of the `four_spaces` version of each example.
- **Proposal:** don't let a reported line set the unit. When the first indented line is reported, take the unit from the next indented line: its width, halved if the first line ends in `with`. About 6 lines.
- **Risk:** low.

### 3. test: add a "no state line is lost" check to `mistakes.rs`
- For every mutation that doesn't add a line, every line number in the original written state tree must still appear in the mutated tree (as any form).
- **Ran:** it flags exactly the two instances of #1 and nothing else.
- **Cost:** about 20 lines. Compute the original set once per file.

### 4. test: run the indentation mistakes on four-space copies
- Run only the indentation kinds (`TooFar`, `Tab`, `TooLittle`, `ColumnOne`) over the `four_spaces` version of each example. This catches #2.
- **Ran:** the full four-space run takes 1.27 s. The only other failures were `SplitWrap`, because the generator's `+2` continuation is odd in a 4-space file; that's a test artifact, not a bug.
- The `for width in [1, 3, 5, 6]` loop in `tests/layout.rs:96` only covers the 2-space file; applying it to `wide` as well would catch the same bug.

### 5. simplify: drop the budget-doubling loop in `recover/structure.rs:367-380`
- Call `within_budget` once with no limit, removing the budget check and the `Option` return.
- **Ran:**
  - all tests pass, including the 2,000-case exhaustive comparison;
  - output is identical on 8 large files;
  - it is 1.5–2× faster on everything I measured, e.g. 5,000 lines: 0.34 s → 0.16 s in release.
- **Saves:** 11 lines and one concept.
- I also tried keeping full paths instead of the rank-compression step. It saves 83 lines but is quadratic (5,000 lines: 3.7 s), so the compression is justified.

### 6. delete: the stray-`with` special case in `core/wrap.rs:196-209`
- **Ran:** removing it, the whole suite still passes, so nothing tests it.
- Without it, `a Title with` (inside a block, nothing under it) still gets its `UnrecognizedLine` on that line, but with a generic hint and one follow-on `UnknownUniqueField`. That cost is acceptable under the new policy.
- **Saves:** 12 lines.

### 7. simplify: remove `Internal` and `HeaderPart`
- **Where:** `problem.rs:64,92-97`, `report/messages/mod.rs:215,351-364`, `diagnostic.rs`, `grammar.rs:105-121`.
- State lines already treat a broken assumption as "doesn't parse". Only the header has a separate internal error, which can't be reached.
- **Proposal:** `header()` returns `MalformedHeader` there too. This needs one sentence changed in `01-parsing.md`.
- **Saves:** about 25 lines, one enum and one public `Kind`.

### 8. simplify: one block identity in the checker (not measured)
- `names::Block` carries both `scope: Option<Scope>` (by index) and `id: BlockId` (by name). Making `BlockId` index-based removes `Scope` and the mapping in `names.rs:180-196`.
- **Saves:** an estimated 15–20 lines and one type.
- **Risk:** medium, because it touches stages and the resolver.

### 9. tests: keep each error kind in one place
- Nearly every `Kind` is covered both in a `concepts/bad/` snapshot (with line and column) and in a `check_*.rs` assertion of kind and position. For example, `check_names.rs`' `SingletonNameCollision` and `DuplicateMemberType` cases repeat `bad/names.concept`.
- **Proposal:** keep the failing cases in the snapshots. Keep unit tests only for schema shape and for what recovery keeps.
- Separately, four tests check near-miss headings and could be one table: three in `sections.rs` plus the one in `recover/line.rs`.
- **Saves:** an estimated 800–1,200 test lines.
- `no_panic.rs` already runs in 0.1–0.2 s, so there's nothing worth gaining there.

### 10. bug (low): the structure search is exponential in depth
- **Input (ran):** 2,000 random state lines, up to 13 levels deep, take more than 120 s in release (58 s without the budget loop).
- Realistic files are fine: 200 lines at 10 levels take 0.74 s.
- Restricting how deep each line may be tried, relative to its written depth, would bound it.
- Only matters if a live editor is a target.

### 11. notes drift
- `02-checking.md:43-44,202-204` says dropped or repeated declaration blocks are not checked, and that a repeated block adds classifications. The code does the opposite on both points, and `repeated_declarations_keep_the_first_block_and_check_the_rejected_block` asserts the code's behaviour.
- **Ran:** an error inside a duplicate set's block is reported.
- The declined item "checking the blocks of dropped declarations" is already the current behaviour. The notes should be corrected.

**Verdict: NOT HAPPY.** #1 and #2 must be fixed first, together with #3 and #4 so they stay caught.

**Size estimate:** `src` could be about 3,950 lines (from 4,170; items 5–8) and `tests` about 3,200 (from 4,420; item 9), equally clear and with the two new checks added.

**Design note:** a typo in the header (`concpet Publishing`) stops all checking. A one-edit repair of `concept`, like the one already done for section keywords, would keep the checker running.

The scratch directory's build output is deleted; about 1.6 MB of case files and copies remain in `/tmp/review-opus-r7/`.
