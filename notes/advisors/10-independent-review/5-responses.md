# Independent review, round 5 (final): responses

Fresh reviewers, commit `8c4ac40`, brief `brief.md`. Saved verbatim.

---

## GPT-6.2 Astra

Reviewed `8c4ac40`. The workspace tests pass. I ran the reproductions below against this commit in `/tmp/review-astra-r5/`; the repository is unchanged. Paths starting with `src/` or `tests/` are relative to `crates/spec/`.

1. **Bug — deleting a concept can leave the application building against it.** `crates/codegen/src/build.rs:47–62` writes current outputs but never retires previous ones. **Ran:** generated `shipping.rs` from `Shipping.concept` containing `a Settings`, removed the concept, and ran `build` again with the same output directory. Rust still compiled a consumer that included `shipping.rs` and constructed `Settings {}`. A clean build and an incremental build disagree. Track the generator’s own outputs and remove obsolete ones after successful validation; do not sweep unrelated files from `OUT_DIR`. **Saves:** no LOC. **Risk:** medium; test two successive builds.

2. **Bug — wrapping depends on whether a prefix parses, not whether the whole classification parses.** `src/core/wrap.rs:49–77,100–113`. **Ran:** under `a set of Notes with`, split `a Status` / `  is Draft or Published`. The reader keeps a value field and rejects the continuation. Also split `a Status is Draft` / `  ro Published`, then reference `a Published Note` elsewhere. One transposition gives `SingleClassificationValue`, `UnrecognizedLine`, and `UnknownSubsetMember`. Try the complete classification before committing to a value-field head; try an unambiguous repair of a continuation before committing to a shorter classification. Preserve the standalone-member boundary. **Mutation:** split at every word boundary, then transpose the continuation’s conjunction. **Saves:** no promised LOC. **Risk:** medium.

3. **Test — the mistake oracle lets the implementation decide which mutations are valid.** `tests/mistakes.rs:187–217`. Empty diagnostics bypass even the schema comparison; for “clear” cases, any diagnostic on the line suffices. In a scratch copy, suppressing tab diagnostics on line 10 made three tab variants “valid”; the test still passed at **29/0/16**. Give mutations an independent expectation: for example, replacing indentation spaces with a tab requires an *error* of kind `TabInIndentation` and an unchanged schema. Keep a separate allowance for edits that genuinely produce valid text. **Saves:** no LOC; closes a demonstrated coverage hole. **Risk:** low.

4. **Bug — valid SSF generates invalid Rust.** `crates/codegen/src/names.rs:77–85`. **Ran:** `a Settings with` containing `an abstract Text`. No reader diagnostics; `rustc` rejects `pub abstract: values::Text` because `abstract` is reserved. Emit `r#abstract` and add it to the existing keyword mapping test. **Saves:** none. **Risk:** low.

5. **Bug — losing a parent binding produces a spurious error on an inherited field.** `src/core/check/resolve.rs:104–121`, `fields.rs:267–278`. **Ran:** `a set of People with` containing `an Email`; `an optional Featured Person with` containing `unique email` and `unique missing`. Besides `MissingSetSingular`, both uniqueness lines error. Restoring `(Person)` fixes `email` without touching it; `missing` remains independently wrong. **Mutation:** remove the explicit singular of a set whose singleton subset references an inherited field. Account for fields of the unresolved candidate parent when explaining failed lookups, without binding a guessed member type or suppressing all unknown fields. **Saves:** none. **Risk:** medium.

6. **Bug — a damaged explicit singular loses the declaration.** `src/recover/line.rs:126–174,216–223`. **Ran:** `a set of People (Person with`, followed by `a set of Featured People` and a field `a Featured Person`. One missing `)` gives three errors. **Mutation:** delete either delimiter of an explicit singular; try restoring the delimiter when the grammar confirms one reading. **Saves:** none. **Risk:** low.

7. **Bug — wrapped lines bypass indentation-jump checking.** `src/core/wrap.rs:122–150`. **Ran:** four spaces before `a Status is`, eight before `Draft or Published`. Zero diagnostics: the continuation disappears before depth checking. **Mutation:** indent the first continuation one extra level. Check its relative depth before marking it consumed; retain the classification. **Saves:** none. **Risk:** low.

8. **Bug — a singular hint can prescribe a second error.** `src/report/mod.rs:13–19,43–50`. **Ran:** `a set of People`, `a set of Cattle`, `an optional Featured Person`. Both declarations suggest `(Person)`; following both suggestions creates a duplicate member type. Use the specific hint only when both the missing declaration and the candidate member are unambiguous. **Saves:** none. **Risk:** low.

9. **Bug — the file boundary never checks the filename rule.** `crates/codegen/src/input.rs:37–63`. **Ran:** the CLI accepts `Billing.concept` headed `concept Shipping` and prints `pub mod shipping`. Compare the filename stem with the successfully read concept at the file boundary, not in `spec::read`. **Saves:** none. **Risk:** low; intentionally rejects previously accepted mismatches.

10. **Delete/simplify — remove duplicate field-checking machinery.** `src/core/check/fields.rs:16–40,74–87,122–126,156–164`; `names.rs:10–25`. The tree already makes a singleton’s `unique` member misfit before field checking, so remove the checker’s singleton flag and unreachable branches (retain public `Kind` compatibility). Put the rejected-container map on `Check` rather than constructing a second `Checker` around it. Derive ordering on `Scope` and sort checked blocks by scope/index directly. **Saves:** roughly 35–50 lines and one type. **Risk:** low; preserve value-type order and current snapshots.

11. **Simplify/test — speed up `no_panic` without reducing its corpus.** `src/core/mod.rs:59–87`. Compare borrowed character-iterator suffixes at the first mismatch instead of allocating two character vectors per spelling comparison. In alternating ten-run batches my scratch implementation reduced median time for the unchanged binary’s tests from **131–132 ms to 121–122 ms**. **Saves:** about 15 lines and 9–10 ms. **Risk:** low; retain Unicode and transposition cases. Keep the separate test binaries. For test-code savings, `tests/state_lines.rs:650–684,800–815` can use one declaration-repair table for `fo`, `A`, `flags`, and `wiht`, preserving hint, block, and subset assertions in about 20 fewer lines.

**Verdict: NOT HAPPY.** The stale generated interface, valid wrap rejection, and false-green mutation cases are the first things I would fix. My estimate is **4,550–4,650 lines of `spec/src` and 4,400–4,650 of `spec/tests`** without sacrificing clarity or coverage; I would not target 1,500 lines of core by moving bookkeeping elsewhere.

---

## Opus 5.5

I'd hold this commit: **NOT HAPPY**. Two plausible mistakes go wrong today: a `unique` on a singleton gets a false message and loses its field, and a missing `a`, `of` or `is` gives several errors. A state section indented with 4 spaces also reads badly, and the structure step slows down sharply when there are many mistakes.

All 135 tests pass at 8c4ac40. I confirmed each bug below by running it through `spec::read` in `/tmp/review-opus-r5/probe` (the state lines follow a standard header). I tested two simplifications on a scratch copy of the crate.

### 1. bug — the singleton `unique` errors can never appear, and the field is dropped
- **Where:** `core/tree.rs:130-138` and `:259-261`, which make `core/check/fields.rs:122-126` and `:158-160` dead code.
- **Problem:** the tree reader treats any `unique` under a singleton as a misplaced line. It reports it as unrecognized and drops the line before the checker sees it.
  - So `UniqueSingletonField` and `UniqueSingletonLine` never fire.
  - The message is false: "This line is not a field, a classification, a `unique` line…", and the hint is wrong.
  - With `a unique Code`, the field `code` disappears from the schema.
- **Input (ran):** `a Settings with` / `  a unique Code` / `  a Theme`, which gives `11:5 UnrecognizedLine`, and `singletons[0].fields` holds only `theme`. The same happens with `  unique code`.
- **Proposal:** keep the misfit cost in the structure step, but in `read_line` mark a line as misplaced only when it is a top-level form inside a block or the other way round. The checker already has the right messages.
- **Saves:** 0 lines; it fixes 2 rules. **Risk:** low.
- **Tests:** neither rule has a failing-case test or a snapshot. Add both.

### 2. bug (recovery) — a missing keyword cascades
- **Where:** `recover/line.rs:66-71`. The repairs can insert only `or` or `and`.
- **Input (ran):**
  - `set of Items with` (no `a`) gives 3 errors: the line itself, `a set of Published Items` (UnknownSubsetSet), and `a Published Item` (UnknownSubsetMember).
  - `a set Items with` is worse. Removing a word wins, so the line is read as the singleton `Items`, with the hint "Remove `set`". That is a wrong reading, and the same 3 errors follow.
  - `a Status Draft, Published, or Archived` gives 2 errors, because the stages never exist.
  - `  Title` followed by `  unique title` gives 2 errors.
- **Mistake kind:** `MissingKeyword`: delete one `a`/`an`, `of` or `is` from each line.
- **Proposal:** widen the `Conjunction` rank into an insertion rank: try inserting `a`, `an`, `of`, `is`, `or` or `and` before each word. It still ranks above removal, so `a set Items` becomes `a set of Items`. That is about 10 lines, and it only runs on lines that failed.
- **Risk:** low; it is about 30 extra parses per broken line.

### 3. bug (recovery) — 4-space indentation reads as nesting
- **Input (ran):** `Vouching.concept` with every indent doubled gives 6 errors, and the schema loses both subsets. Each later declaration (indented 4 spaces) is read as a set field of the block above it, 8 spaces deep. A generated file with 100 blocks gives 101 errors.
- **Mistake kind:** `FourSpaces`: the whole state section written with 4 spaces per level. It should give at most 1 error and the same schema.
- **Proposal:** in `layout.rs`, if the first state line is indented 4 spaces and every state line's indent is a multiple of 4, report it once and divide by 4. This needs your decision; see the design note.

### 4. bug — the structure step slows down sharply as mistakes add up
- **Where:** `recover/structure.rs:156-206`.
- **Problem:** every candidate clones its full `depths` vector and compares it whole. That is O(n) per step, repeated for each budget round.
- **Input (ran, release build):**

| State section | Time |
|---|---|
| 800 lines, 200 lines indented too far | 1.1 s |
| 1,600 lines, 400 lines indented too far | 9.5 s |
| 1,600 lines with 4-space indentation | 18 s |
| 24,000 lines, 120 mistakes | 242 s |

  This matters for live checking in an editor.
- **Proposal:** keep a back-pointer list of (previous candidate, depth) instead of `depths`. Break ties with (rank, the previous candidate's place in the sorted frontier, this line's distance, depth), which is the same order as the current comparison.
- **Note:** the budget must stay. Removing it gave the same output but was 4–1000× slower; the 1,200-line file went from 0.03 s to 40 s.

### 5. delete — `fits_as_written`
- **Where:** `core/tree.rs:141-160` and `:177-187`.
- **Problem:** the search already returns the as-written reading when it costs 0, so this is only a fast path.
- **Ran on the copy:** all tests passed (the mistakes baseline did not move), and output was byte-identical on my inputs. Cost: 6,000 valid lines went from 0.09 s to 0.12 s.
- **Saves:** about 25 lines. **Risk:** low.

### 6. simplify — call `recover` directly instead of passing functions
- **Where:** `lib.rs:39-58`, `core/mod.rs:15-19`, `layout::read` (2 parameters), `tree::read` (2 parameters), `check/mod.rs:16-45` (the `SupplyNames` alias and the `reserves` field), and `wrap::RepairLine`.
- **Problem:** each function pointer has exactly one implementation, and it is fixed in `lib.rs`; users don't choose them. That is indirection with no duplication behind it (guideline 1). The core still knows about recovery anyway.
- **Saves:** about 30 lines, 2 type aliases and the closure in `core::concept`. **Risk:** none for behavior. I did not run this one.

### 7. simplify — sort the field-checking blocks once
- **Where:** `core/check/fields.rs:22-61` and `names.rs:221-236`.
- **Problem:** blocks are sorted by ancestor count, then sorted back by `(Scope::order, index)`.
- **Proposal:** have `bind_names` make three passes (sets, singletons, subsets) so the blocks are already in schema order. Check them in ancestor order, store each result at its block's index, and apply them in index order.
- **Saves:** about 12 lines and `Scope::order`. **Risk:** low. Not run.

### 8. test — fold the repair tests into one table
- **Where:** `tests/state_lines.rs:650-800`.
- **Problem:** five tests (keyword, capitalize, lowercase, add `and`, extra `with`) share one shape: a diagnostic, a hint, and "the name still resolves". `mistakes.rs` already checks the same repairs more strongly, across every example line.
- **Proposal:** keep the tests that check the repaired word's position (removing a word, adding `or` to a wrap), and make the rest one table.
- **Saves:** about 70 lines.

### 9. test — gaps
- Add the two singleton `unique` failing cases from item 1.
- Add the `MissingKeyword` and `FourSpaces` mistake kinds.
- No example concept has a wrapped classification, so `BrokenWrap` runs exactly once. The continuation-line failures that do exist come only from the small subset-stage fixture. Adding a wrap to one example, or a second fixture, would exercise all 13 kinds on wraps.
- `no_panic.rs` takes 0.11–0.13 s, so it isn't worth speeding up; `mistakes.rs`, at about 1.0 s, is most of the run.

### Checked, nothing found
- 77 extra mutations of the examples: copying a line in a block (38) and swapping letters in a referenced type name (39). Every one gave at most one error.
- Wraps with typos, junk or a missing `or`; seq-field blocks; repeated `state` sections; damaged explicit singulars.
- Determinism: the structure step's map order can't change the result, because candidates are compared by a total order.

**Verdict: NOT HAPPY.** Items 1–3 should be fixed first; item 4 matters before editor use.

**How small it could get:** `src` about 4,450 lines (`core/` about 2,550) and `tests` about 4,750, from about 4,770 and 4,940 today. Getting `core/` to 1,500 would mean taking the recovery bookkeeping out of `core/check` (`needs`/`declares`, the rejected-field map, `UnavailableType`), which this layout doesn't do.

**Design note:** whether a whole section indented 4 spaces per level is one mistake (item 3) is a layout decision for you. Relatedly, removing a keyword (`set`) should probably never win over keeping the line's kind of declaration.
