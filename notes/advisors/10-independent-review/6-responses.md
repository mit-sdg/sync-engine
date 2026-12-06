# Independent review, round 6: responses

Fresh reviewers, commit `66ba8e4`, brief `brief.md` (with the updated error-handling bar). Saved verbatim.

---

## GPT-6.2 Astra

Reviewed `66ba8e4`. `cargo test -p spec --locked --offline` passed. I ran each bug input below through `spec::read` in scratch. Paths are relative to `crates/spec/`.

1. **Bug — omitting a section hides an independent header error.** `src/core/layout.rs:242–253`, `src/report/mod.rs:29–38`. Input: `concept Test [Item, Item]\npurpose\nprinciple\nstate\n`. The only diagnostic is `MissingSection`. Append `actions\n` and `DuplicateParameter` appears at 1:21. The mistakes are not on the same line: the reader assigns the omission to the header, then uses that synthetic location to suppress a real error. **Proposal:** keep missing-section diagnostics out of the per-line error budget; this also lets the reader identify *all* missing sections. **Mistake kind:** omit each required section in a file with an independently damaged header. **Saves:** none; **risk:** low, some snapshots change.

2. **Bug — indentation jumps in actions and queries go unreported.** `src/core/layout.rs:187–208,292–305`. With two-space indentation established, `actions\n  run\n      requires approval\n` produces **no diagnostic**: the body jumps from level one to level three. `01-parsing.md` requires reporting jumps; only state goes through the block checker. **Proposal:** check consecutive significant depths in raw sections, starting at the heading, without trying to parse action syntax. **Mistake kind:** push a raw body line one level beyond a legal increase, including the first body line. **Saves:** none; **risk:** low.

3. **Bug — a valid four-space file loses indentation in its public raw text.** `src/core/layout.rs:292–305`. Input: `concept Test\npurpose\n    prose\nprinciple\nstate\nactions\n    run\n        nested\n`. `concept.actions.text` is `"run\n  nested"`, not `"run\n    nested"`. Removing the section indent is correct; replacing the remaining four spaces with two is not preserving raw text. The four-space mutation compares schemas, which contain neither actions nor queries. **Proposal:** strip one actual section indent rather than reconstructing every level with `"  ".repeat(...)`; assert the returned `Text` for both widths. **Saves:** none; **risk:** low, observable only to raw-text consumers.

4. **Bug — a file-margin comment becomes purpose text.** `src/core/layout.rs:185–205,276–289`. Input: `concept Test\npurpose\n  public prose\n-- documentation for the next section\nprinciple\nstate\nactions\n`. The returned purpose is `"public prose -- documentation for the next section"`. The comment is at the margin, not in the indented prose body. **Proposal:** skip margin-only comments before appending body lines; keep *indented* `--` prose and `Rule:` text unchanged. Test the same comment at columns one and three. **Saves:** none; **risk:** low.

5. **Simplify — keep inheritance for checked stages, not hypothetical ones.** `src/recover/names.rs:46–93,159–184`, `src/core/check/resolve.rs:120–145`. A checked stage has one enclosing subset. It is the replay of possible readings of *failed* classifications that requires a multi-parent graph, source-order link sorting, a second cycle check, and visited-set traversal. **Proposal:** only checked declarations establish inheritance. Keep checking rejected blocks for independent mistakes, but allow an unresolved inherited `unique` reference to be reported when the supposed parent classification did not bind. The resolver can then follow a single parent chain; retain cycle detection when adding a checked link. **Saves:** roughly 35–50 source lines and the failed-stage graph concept. **Risk:** medium for recovered schemas, none intended for valid schemas; retain the forward-reference and transitive-inheritance tests.

6. **Test speed — keep the entire `no_panic` corpus.** `src/recover/line.rs:88–103`, `tests/no_panic.rs:65–93`. Most edits to random text still cannot start any state form. In a scratch copy, rejecting edited strings that start with none of `a `, `an `, `unique `, or `Rule:` before invoking pest reduced the unchanged `no_panic` binary from **0.42 s to 0.16 s**. **Proposal:** put that necessary-prefix check with the grammar entry points, not in the random generator. **Saves:** about 0.26 s in this debug run, without dropping a seed, line, or batch. **Risk:** future line introducers must update the guard; test it against the grammar.

7. **Delete — the pair oracle filters a case that cannot occur.** `tests/mistakes.rs:195–208,312–342`. A `Single` is retained only for a successful `Repair` with one edit on one physical line. Its oracle has already required exactly one error on that edited line, and pair selection picks two distinct lines. Neither error can therefore land on the other edit, despite the two-direction filtering loop. **Proposal:** store one `LocatedError` per retained single and pass the two errors directly to `check_pair`. Keep the separately constructed relationship fixtures. **Saves:** about 15–20 test lines and one vector per retained single; **risk:** low. I would leave the test binaries separate.

**Verdict: NOT HAPPY.** The blocking findings are missing diagnostics and incorrect returned text, not extra recovery messages. I estimate roughly **4,700–4,800 source lines** and **4,900–5,050 test lines** could retain the valid-file behavior and rule coverage, against 4,863 and 5,235 today.

---

## Opus 5.5

# Review of commit 66ba8e4: the `spec` crate

I judged everything against the updated bar: extra messages after a mistake are acceptable. All findings below were run through `spec::read` from a scratch crate in `/tmp/review-opus-r6/`. Timings are from a release build; debug builds, which `cargo test` uses, are about 10× slower. I deleted the scratch build output afterwards.

## Ranked items

### 1. Bug (slowness): choosing the block structure gets cubically slower as corrections pile up
- **Where:** `recover/structure.rs`, `within_budget` (`max_depth = parents.len() + 2`).
- **Problem:** Once any later line needs a collection (a `unique` line or a `unique` modifier), the search keeps whole scope stacks. The budget doubles until it covers the total correction cost, and as it grows, deeper and deeper candidate depths become affordable. So the number of states, and the time, grows with the number of mistakes.
- **Input (ran):** N copies of `a set of ItemNs with` / `  a Title` / `a Name` / `  a Body` / `  unique title`:
  - N=150: 0.55 s; N=300: 4.45 s.
  - A 3,000-line file with 600 mistakes ran for 82 s before I stopped it.
  - The same input without the `unique` lines takes 0.08 s.
- **Why the speed test misses it:** `many_misplaced_lines_read_quickly` has no `unique` line, so it never takes the slow path.
- **Proposal:**
  - Cap candidate depths at the deepest written depth plus 1 (2 lines). N=300 drops from 4.45 s to 0.02 s, and every test still passes, including the exhaustive-search comparison.
  - With the cap in place, the `Parents::Depth` / `by_depth` / `last_unique` mode is no longer needed. I made it always keep scopes: all tests still pass and the cases above run in ≤0.04 s.
  - Add a `unique` line to each block in the speed test.
- **Saves:** about 40 lines and one type (`Parents`).
- **Risk:** low; the exhaustive comparison passes.

### 2. Bug (slowness) and simplification: repairing wrapped classifications costs at least quadratic time
- **Where:** `core/wrap.rs`, `Wrap::read`. For every prefix length it runs a full one-edit repair (`recover::line::state` with `Site::Wrap`).
- **Input (ran):** `a set of Items with` / `  a review action` followed by N deeper lines of `review (item: Item, rating: Rating) : (review: Review)`:
  - N=80: 2.26 s release.
  - N=40: 20 s debug.
  - A broken `a Status is` head followed by 80 continuation lines: 1.42 s.
- **Proposal:** Join a wrap only when the joined text parses as a classification; otherwise the head and its continuation lines report on their own. This removes the repair loop, `unread`, `parsed_head`, `Site::Wrap` and the `InsertKeyword("is")` position fix.
- **Saves:** about 45 lines. With item 1 also applied, `no_panic.rs` drops from 0.40 s to 0.16 s (measured).
- **Cost:** a broken wrapped classification now gives two messages instead of one. Measured: `classifications.expected` changes, and the `SplitWrap` broken-`ro` mutation fails its exactness assertion.

### 3. Bug: purpose and principle text gets indentation errors, contrary to `01-parsing.md`
- **Where:** `layout.rs`, `read_line`, which runs the indentation checks even when `prose` is true. The test `sections.rs` `prose_keeps_double_hyphens_and_reports_bad_indentation` asserts the opposite of the note.
- **Problem:** The note says "Indentation messages are not given in purpose and principle." The code gives them, and prose also sets the file's indentation unit.
- **Input (ran):**
  - `purpose` / `  Two.` / `   three continuation.` gives `OddIndentation`.
  - A tab in the purpose gives `TabInIndentation`.
  - `purpose` / `    p` with two-space state lines makes every state and actions line `OddIndentation`.
- **Proposal:** Skip the indentation checks, and setting the unit, for prose lines. Or change the note if the code is what you want. Either way, one of the two is wrong.

### 4. Bug: a comment at the left margin between sections becomes part of the purpose or principle
- **Where:** `layout.rs`, in `read`, the `body` test (`line.is_blank()` treats a comment-only margin line as body text) and `prose()`.
- **Input (ran):** `purpose` / `  Publish drafts.` / blank line / `-- The model` / `principle …`. The purpose text becomes `"Publish drafts.\n\n-- The model"`. The example files use margin comments (`-- Reviewing.concept`).
- **Proposal:** Treat a comment-only line at the left margin as blank in every section; only indented prose keeps `--`. About 2 lines.

### 5. Simplify: remove the `needs` / `declares` suppression of follow-on name errors
- **Evidence (ran):** I turned it off in `report::diagnostics` by setting `explained = false`. The mistakes test went from 20 single / 0 pair / 3 schema failures to 20 / 1 / 3. The one new failure is the hand-written `people.concept` pair. Across about 1,000 ordinary mutations, this machinery changes nothing, because line repair already prevents the cascades.
- **What goes:**
  - all of `recover/names.rs`
  - in `problem.rs`: `Key`, `MemberSpelling`, `SetName::UnboundMember`, `needs`, `declares`, `needing`, `unrecognized()`
  - `reserves`, `new_value` and `UnavailableType`
  - the resolver's `local_domains`, `inherit_scope`, `unbound_parent` and `unbound_fields`
  - the fixpoint loop in `bind_types`, `container_problem` and `Check.rejected`
  - `sole_undeclared_member`
  - probably `Unrecognized.readings` and `block()`
- **Must change:** `UnavailableType` maps to `Internal`. Without suppression it surfaces as an "internal error" (seen in the run), so those lookups must simply leave the field unresolved.
- **Saves:** about 450–500 lines of source, plus about 400 lines of tests (`check_recovery.rs`, the suppression tests in `state_lines.rs`, the unit test in `report`). The `concepts/bad` snapshots need refreshing.
- **Risk:** more messages after rejected declarations, which is now acceptable. The "`Person` is used below" hint is lost unless it is kept with a roughly 10-line scan.

### 6. Simplify (larger, optional): drop the ranked choice of block structure
- **What:** Replace the exact search with reading depths as written. A jump reads one level below the previous line; lines under a leaf get one `IndentedTooFar`; `MissingWith`, `EmptyWith` and misplaced forms are reported as they stand.
- **Problem:** Every mistake still gets a message on or next to its line, but some hints get worse. For example, a field pulled out of its block reads as a singleton missing `with`.
- **Saves:** about 400 lines of source (`structure.rs`, `Facts`, `Form`, `Placement`), about 300 lines of tests (`structure/tests.rs`, most of `state_structure.rs`), and item 1's risk for good.
- **Risk:** medium. The mistakes test's exact oracle has to become "at least one error at the edit".

### 7. Tests: the mistakes test under the new bar
- **Where:** `mistakes.rs`, `mutations.rs` and `report.rs`, about 1,000 lines; it is the slowest test at 1.5 s.
- **Proposal:** Change the oracle to:
  - at least one error at the edited line or its opener;
  - the same schema for `Repair` mutations;
  - for pairs, an error at each edited line, so nothing is hidden.

  This drops the `Relation` sampling, `error_shape`, the `alternate_reading` table, the exact-union comparison and the baselines.
- **Saves:** about 550 lines.

### 8. Tests: move the hint table into a snapshot
- **Where:** `one_edit_repairs_keep_the_schema_and_explain_the_edit` in `state_lines.rs` (about 135 lines).
- **Problem:** It checks hint wording that is only partly in the snapshots (`fo`, `Remove with`, `Add a` and lowercasing are missing); schema equality is already covered by the mistakes test.
- **Proposal:** Move the broken lines into a `concepts/bad/` repairs file. That tests wording and position in one place.
- **Saves:** about 120 lines.

### 9. Docs (one line each)
- `notes/ssf/06-singletons.md` (Examples) writes `an optional Parent Folder`. The reader rejects it with `UnknownSubsetMember`, which is right under `03-names`; the example should be `an optional parent Folder`.
- `01-parsing.md` and `02-checking.md` still name `state.rs`, `errors.rs`, `errors/` and `hints.rs`.

## What came back clean
- Fuzzing about 35,000 random files gave no panics, no internal errors and no out-of-order positions.
- Reading the same file twice always gave the same output (checked every 50th file), and I found no hash-map order in the output.
- The SSF note examples came back clean, apart from fragments and examples that are deliberately invalid.
- I found no wrongly accepted mistake in the checker beyond the decided cases.

**Verdict: NOT HAPPY.** Items 1–4 must be done first: two real slowdowns, a note/code conflict that rejects valid prose, and a wrong purpose text on a valid file. Item 5 is strongly recommended: it is about 500 lines that measurably buy one hand-made case.

**Size estimate:**
- `src`: about 4,300 lines with items 1, 2 and 5; about 3,900 with item 6 as well.
- `tests`: about 3,800 lines with items 5, 7 and 8 (about 3,500 with item 6).

Both stay just as clear, and every rule that has a failing-case test keeps one.
