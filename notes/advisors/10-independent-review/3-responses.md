# Independent review, round 3: responses

Fresh reviewers, commit `3359122`, brief `brief.md`. Saved verbatim.

---

## GPT-6.2 Astra

---

At `3359122`, all 121 tests pass. I found two cases where one indentation mistake changes the recovered schema, plus a valid input that makes the test harness itself panic.

1. **Bug — lines under a `seq` field can create fields and stages on its owner.** I ran this state through `spec::read`:

   ```text
   a set of Lists with
     an items seq of Item
       a Status is Open or Closed
   ```

   The reader reports `UnexpectedIndent`, then adds `status` to `Lists` and creates the stages `Open Lists` and `Closed Lists`. The parsing notes specify syntax-only recovery under a `seq` field. The `if field.with` guard sends a `seq` without `with` through ordinary field recovery, which promotes its children. Handle both `seq` forms in the same arm and test that the schema contains only `items` and has no classifications or stages. **Saves** a spurious field and two stages in this example. **Risk** low. [state.rs:100](crates/spec/src/state.rs#L100)

2. **Bug — an indentation jump can turn a correctly indented field into a singleton.** I ran this exact indentation:

   ```text
   state
       a set of Notes with
       a Title
   ```

   Only the declaration has two excess spaces. The result is `IndentationJump`, `EmptyWith`, an empty `Notes` set, and a top-level `Title` singleton. The even-space jump branch records the full erroneous depth, so the tree builder sees two siblings. Recover the declaration at the next permitted depth, retaining its written column for diagnostics. Add a regression that checks both `Notes.title` and the absence of a singleton. **Saves** one misleading diagnostic and preserves the field. **Risk** medium because recovery also needs to handle a whole block shifted together. [layout.rs:73](crates/spec/src/layout.rs#L73) · [state.rs:39](crates/spec/src/state.rs#L39)

3. **Bug — the mutation harness panics on a valid example with empty state.** I ran the three mutation tests against a scratch example with header `concept Counting`, ordinary purpose and principle, and `state` immediately followed by `actions`. All three panicked with a zero divisor. Drop and repeat select from empty `word_lines`. Swap also needs two eligible lines, and this example has only its header. Skip each unavailable operation individually so the harness still exercises dropping and repeating the header. **Saves** three false test failures when such an example is added. **Risk** low. [no_panic.rs:144](crates/spec/tests/no_panic.rs#L144) · [no_panic.rs:209](crates/spec/tests/no_panic.rs#L209)

4. **Bug — a malformed wrapped classification hides an independent indentation error.** I ran this block:

   ```text
   a set of Notes with
     a Status is
       Draft or Published
         a Label
       Archived
   ```

   Only `UnrecognizedLine` appears. Correcting the list to `Draft, Published,` followed by `or Archived` still leaves `a Label` illegally indented. Check each continuation’s children while assembling the text. This preserves the single diagnostic for the malformed list and reports the separate indentation mistake at `a Label`. **Saves** a second edit-and-check cycle. **Risk** low. [state.rs:187](crates/spec/src/state.rs#L187)

5. **Simplify — give failed-line recovery one return type.** `wrapped` currently returns `Option<(String, Option<Field>)>`. Both callers unpack the three outcomes and separately decide when to call `reject` or `unrecognized`. A recovery function returning `Result<(String, Field), Text>` can handle ordinary failures and malformed wraps itself. The member caller keeps a successful field. The top-level caller uses the joined text to report a misplaced classification. **Saves** roughly 10–15 lines and removes the nested option. **Risk** low if the existing joined-text, location, and syntax-only recovery tests stay intact. [state.rs:55](crates/spec/src/state.rs#L55) · [state.rs:122](crates/spec/src/state.rs#L122)

6. **Test — run the existing mutation corpus faster without dropping inputs.** I counted 397 distinct mutated example texts across the three fixed seeds. A scratch version generated them in the original order, then checked batches by fixture in scoped threads. Across seven runs per version, median time for the `no_panic` binary fell from **120 ms to 70 ms** on this host, with the same position, ordering, and `Internal` assertions. **Saves** about 50 ms here. **Risk** low for coverage, with machine-dependent timing. I would keep the 13 integration binaries given the existing rebuild measurements. [no_panic.rs:169](crates/spec/tests/no_panic.rs#L169)

7. **Delete — fold three parser checks into existing cases.** The recovery table already asserts multiple independent diagnostics. Its cases can absorb the two-bad-lines check. The classification-list test can exercise a three-value list without an Oxford comma and put `optional unique` on its explicitly named classification, asserting both written flags. That preserves the distinct grammar assertions while eliminating three standalone setups. **Saves** roughly 30 test lines and three reads. **Risk** low. [state_lines.rs:106](crates/spec/tests/state_lines.rs#L106) · [state_lines.rs:406](crates/spec/tests/state_lines.rs#L406)

**Verdict: NOT HAPPY.** The `seq` and indentation-jump cases deserve priority because callers receive invented schema entries after a single editing mistake.

**Size estimate:** roughly **3,280 lines of `src`** and **3,130–3,150 lines of tests**, including the missing regression cases.

---

## Opus 5.5

I found three bugs and confirmed each by running the input through `spec::read` from a scratch crate in `/tmp/review-opus-r3/probe`. The code is otherwise lean and every test passes. I made no changes to the repository.

## Ranked findings

**1. Bug: a typo on a set's declaration line leads to errors on correct lines further down**
- **Where:** `check/names.rs:41-44` (the `rejected` list) and `rejected_words`.
- **Problem:** When a declaration line matches no form, its words go on the rejected list, but its member type does not. The list gets `Notes` but never `Note`. So any later line that uses `Note` gets an error.
- **Input (ran it):**
  ```
  a set of Notes wiht
    a Title
  a set of Flagged Notes
  a set of Users with
    a Flagged Note
  a Flagged Note is Pinned
  ```
  Output: `UnrecognizedLine` 10:3, `UnexpectedIndent` 11:5, `UnknownSubsetMember` 14:5, `UnknownContainmentMember` 16:13.
  - The first two follow the design for unrecognized lines.
  - The last two come only from the `wiht` typo.
  - A typo in `with` or `set` on a declaration is a very plausible mistake.
- **Proposal:** After collecting rejected words, also add each word with a final `s` removed: `rejected.extend(words.filter_map(|w| w.strip_suffix('s')))`. The existing `retain` already takes kept sets' member types back off the list.
- **Saves:** −2 lines. **Risk:** low. Extra stems such as `Statu` are harmless.

**2. Bug: a named collection of a parameter's set gives no warning**
- **Where:** `check/warnings.rs:38-44`.
- **Problem:** The `ValueTypeIsSetName` check skips sets the state never declares (`declared == Written`). So `a pinned set of Items` beside `[Item]` silently makes `Items` a value type. `NearValueType` doesn't catch it either, because `Item` is shorter than five letters. Collecting a parameter's members (`a members set of Users`) is the most common case.
- **Input (ran it):** `a set of Notes with` / `  a pinned set of Items` with header `[Item]`. Result: no diagnostics. The same input with a declared `a set of Tags` warns.
- **Proposal:** Remove the `declared == Written` condition from the first `find`. The hint ("Write `Item` for a member of `Items`") still reads correctly.
- **Saves:** 1 line. **Risk:** none.

**3. Bug: irregular plurals of a parameter are accepted silently**
- **Where:** `check/types.rs:85-95` (`element`), `check/names.rs` `bind_set`, and `check/warnings.rs::value_type`.
- **Problem:** The irregular-plural warning only compares against sets the state declares. A parameter's set is always named P + `s`, so `[Category]` gets an implicit set `Categorys`.
- **Inputs (ran both):**
  - **A collection field.** `[Category, Class]` with `a set of Categories` gives element `Value("Categorie")` and no diagnostic at all. `a set of Classes` does warn (`NearValueType`, "Did you mean `Class`?"), so the two endings behave differently.
  - **A declaration.** `[Category]` with `a set of Categories with` / `  a Name` silently makes a second, concept-owned set with member `Categorie` and puts the fields there. `a Category` then points at the empty implicit set. The only symptom is a misleading `UnknownSubsetMember` once `a Featured Category` is used.
- **Proposal:** Apply the existing `ies`/`es` test in reverse:
  - in `value_type`, warn when the value type equals a member type with `y` → `ie`, or a member type plus `e`;
  - in `bind_set`, when there is no explicit singular, warn when the name is a parameter's `ies`/`es` plural.
  
  Suggest `(Category)` in both cases. This needs about 10 lines and one new message in `errors/`.
- **Risk:** low. Both tests use exact endings, as the current rule does.

**4. Bug (currently pinned by a test): a `with` block on a seq field gives two messages**
- **Where:** `state.rs:107-115`.
- **Input (ran it):** `  a steps seq of Step with` / `    a Title` gives `SeqFieldBlock` 11:5 and `UnexpectedIndent` 12:7.
- **Problem:** The author made one mistake, and `SeqFieldBlock` already explains it. The extra message breaks guideline 7.
  - The missing-`with` case already does what this fix proposes: one message, block still read.
  - `01-parsing.md` can be read as allowing both messages ("under a `seq` field … for syntax only").
  - It is pinned by `check_fields.rs:191` and `fields.expected:21`.
- **Proposal:** Delete `self.no_block(node);` in that arm, then update the test and the snapshot.
- **Saves:** 1 line plus 1 test line. **Risk:** none.

**5. Simplify: build `value_types` in the fields pass**
- **Where:** `check/mod.rs:39-76` and `check/fields.rs` (`seen_values`).
- **Problem:** `warn_value_type` already visits each `Type::Value` once, in field order, using the `seen_values` set. A second tree walk (`collect_field_values` and `collect_value`) then rebuilds the same list.
- **Proposal:**
  - Turn `seen_values` into a `Vec<String>` and move it into `schema.value_types` at the end.
  - Have `fields::check` visit blocks in the order sets, singletons, subsets (one stable `sort_by_key` on the scope). `names.blocks` interleaves singletons and subsets in source order, so without the sort the decided order would change.
- **Saves:** about 20 lines and one walk.
- **Risk:** only files that have errors are affected. The nested fields of a collection whose element fails would add their value types. The schema isn't trustworthy with errors anyway.

**6. Simplify: tidy the error paths in `state.rs`**
- **Problem:** `top()` builds the error with a nested `match` plus an `if field.is_some()` swap. Also, `members`, `recover_members` and `append_members` are three helpers for "read the children".
- **Proposal:**
  - Match on `self.wrapped(..)` directly, with three arms: `(text, Some(_))` replaces the error with the `ClassificationOutsideSet` one, `(text, None)` rejects the text, and `None` calls `unrecognized`.
  - Keep one `members(node) -> Vec<Member>` and one `read_into(node, &mut Vec)`.
- **Saves:** about 12 lines. **Risk:** none.

**7. Tests: merge the single-mistake tests into tables**
- **Problem:** About 15 tests share one shape: a few lines, one diagnostic, one assertion about what was kept or dropped. Every one of those diagnostic kinds and positions is also pinned in `concepts/bad/*.expected`. I checked: all 63 kinds except `Internal` appear in the snapshots.
- **Examples:** `a_parameter_can_only_be_listed_once`, `a_parameter_sets_name_is_reserved…`, `a_repeated_singleton…`, `a_subset_takes_one_qualifier`, `a_repeated_subset…`, `a_field_cannot_hold_a_singleton`, `a_subset_member_field_requires…`, `a_collection_cannot_be_optional` and `…_unique`, `a_subset_cannot_contain_itself`, `a_known_set_allows_both…`, and most of `check_warnings.rs`.
- **Proposal:** Use one table per file. Each row holds the lines, the expected diagnostics, and a count of what's kept (fields, subsets, uniques or containments). Keep separate tests only where the schema shape itself is the point.
- **Saves:** about 100 lines. **Risk:** low.
- **Related:** `keyword_hints_allow_lowercase_typos_and_wrong_case` tests grammar hints and belongs in `state_lines.rs`, not `check_warnings.rs`.

**8. Tests: missing failing cases**
- No test covers bugs 1–3. Each needs one table row:
  - the `wiht` declaration line followed by `a Flagged Note`;
  - `a pinned set of Items` beside `[Item]`;
  - `a set of Categories` beside `[Category]`.
- No test covers children under a seq field without `with`. Today they are read into the enclosing block (`state.rs:116-119`), which is a decision worth pinning.

**9. Tests: `no_panic.rs` speed**
- It takes 0.12 s, the slowest binary, but most of the 0.5 s run is starting 13 binaries.
- Merging its three mutation tests would make them run one after another and lose their parallel threads.
- I'd leave it as is. Nothing cheap makes it faster without reading fewer inputs.

## Verdict

**NOT HAPPY.** Items 1–3 are real bugs that plausible single mistakes trigger, and each fix is small. Item 4 is a one-line fix if you accept that reading of the recovery policy.

**Size estimate:**
- `src`: about 3,150 lines (from ~3,290), after items 5 and 6 and the small additions for item 3.
- `tests`: about 2,900 lines (from ~3,160), after item 7, with no rule losing coverage.

**Design note:** a typo in `with` on a line that has a block (`a set of Notes wiht`) always gives a second message, `UnexpectedIndent`, at the first child. `01-parsing.md` asks for this, but it is the most common way one mistake produces two messages. Consider skipping `UnexpectedIndent` under unrecognized lines that end in a near-miss of `with`.

---

## Fable 5.2

# Independent review of `spec` at 3359122

**Verdict: NOT HAPPY.** Items 1–5 are small recovery or warning bugs that need fixing first; the rest is optional.

I ran every bug input through `spec::read` from a scratch project. I also tried the fixes for 1–5 together in a scratch copy: each gives the intended output, and the only tests that fail are the two that pin item 3.

## Bugs

1. **bug: a plural element in a named collection is silently an opaque value type**
   - **Where:** `check/warnings.rs:43`.
   - **Problem:** `ValueTypeIsSetName` skips implicit parameter sets, and `NearValueType` needs five letters, so a four-letter parameter gets no warning at all.
   - **Input (ran):** with `[Item]`, `a set of Carts with` / `  an items set of Items`. No diagnostics; the element is `Value("Items")`. With `[Author]`, `Authors` does warn.
   - **Proposal:** drop `set.declared == Declared::Written &&`.
   - **Risk:** none seen.

2. **bug: a classification wrapped before `or` gives three messages**
   - **Where:** `state.rs:185-188`.
   - **Input (ran):** `  a Status is Draft, Published` / `    or Archived` gives `UnrecognizedLine`, `UnexpectedIndent`, `UnrecognizedLine`. The same happens with a trailing `, or` on the first line.
   - **Proposal:** try the join for any failed line that has lines under it. Keep the "one message, lines under it not read" path only when the line ends in ` is` or `,`. About +3 lines.
   - **Risk:** this accepts the wrap, which widens the format. If the designer wants it rejected, it should still be one message.

3. **bug: a seq field with a block gets a false second message**
   - **Where:** `state.rs:105`.
   - **Input (ran):** `  a steps seq of Step with` / `    a Duration` gives `SeqFieldBlock` plus `UnexpectedIndent`, whose hint says "Only a line ending in `with` has lines indented under it".
   - **Proposal:** delete the `no_block` call on that branch (−1 line).
   - **Risk:** it is pinned by `check_fields.rs:204` and `fields.expected`.
   - **Related, not fixed:** `a sett of Notes with` and `a set of notes with` followed by fields get the same false hint from `state.rs:135`. Skipping `no_block` when the line ends in ` with` would fix it.

4. **bug: prose indentation is rejected**
   - **Where:** `layout.rs:190-191`.
   - **Problem:** `notes/spec/01-concept-file.md` says nothing in purpose or principle is interpreted, but a hanging indent, a 3-space bullet or a tab there is an error.
   - **Input (ran):** under `purpose`, `  Group items` / `      under categories.` gives `IndentationJump`.
   - **Proposal:** extend the line's indentation diagnostic only when the section is `State` or later (+2 lines).
   - **Risk:** low.

5. **bug: one extra space on a field gives two messages**
   - **Where:** `layout.rs:68`, `state.rs:176`.
   - **Input (ran):** `  a Title` followed by a sibling `a Body` with one extra space gives `OddIndentation` plus `UnexpectedIndent`.
   - **Proposal:** in `no_block`, skip a child whose `indent` is odd, since it is already reported (+2 lines).
   - **Risk:** low.

6. **bug (minor): wrong keyword hint**
   - **Where:** `hints.rs:50-61`.
   - **Input (ran):** `  a width number` gives "Did you mean `with` instead of `width`?".
   - **Proposal:** only suggest `with` for the last word of the line.

## Less code

`src` is close to its floor given the decided recovery policy; I found no large cut.

7. **simplify: walk blocks directly when collecting classifications**
   - **Where:** `check/classifications.rs:12-46`.
   - **Proposal:** replace the `declarations` tuple list, its sort and `local_names` with `for block in &names.blocks`, using one local set per block.
   - **Saves:** 8 source lines and 17 test lines.
   - **Risk:** it changes which of two conflicting classification lines gets `ClassificationValuesDiffer` when one sits in a repeated declaration. That is two mistakes on the same names, and `02-checking.md` already says "block order". I ran it: only `a_repeated_block_cannot_claim_a_classification_before_an_earlier_line` fails.

8. **simplify: one helper for lines under a line that takes no block**
   - **Where:** `state.rs:159-174`.
   - **Proposal:** `fn stray(&mut self, node) -> Vec<Member>` (`no_block` then `members`) replaces `recover_members` and `append_members`. Callers either `extend` with the result or drop it.
   - **Saves:** about 10 lines and two helpers.
   - **Risk:** none; not run.

9. **delete: dead conditions** (each mutant survives because the condition changes nothing)
   - `fields.rs:154`: `&& !matches!(scope, FieldScope::Singleton)`; a singleton's uniques are discarded anyway.
   - `state.rs:185` and `state.rs:211-213`: the `Kind::Internal` checks.
   - `concept.pest`: `~ end` wherever `sp` or `EOI` follows (`with`, `set_of`, `seq_of`, `"is"`, `"of"`).
   - **Saves:** about 6 lines.

## Tests

I applied 124 single-rule mutations to a scratch copy; 94 were caught (12 only by the snapshots) and about 28 survived.

10. **test: rules with no failing case** (the mutant passes all 121 tests)
    - `types.rs:45`: `a Verified User` when `Verified` is a subset of another set (`a set of Verified Accounts`) must be `UnknownSubsetMember`.
    - `fields.rs:268`: `unique name` after `unique name and email` is not a repeat.
    - `containment.rs:86`: an unknown subject with a known target must not be recorded.
    - `concept.pest:70-73`: the word boundary for `set`, `seq`, `of`, `with`, `unique`, `optional` (`a settings Config`, `an offset Number`), and `_` in names. Add rows to the table at `state_lines.rs:527`.
    - `state.rs:84`: lines indented under a top-level `Rule:`.
    - `fields.rs:197`: the pair-field warning when the element is a subset member.
    - `layout.rs:64`: a line indented by one no-break space.
    - **Cost:** about 20 lines as rows in existing tables.

11. **test: duplicates and tables**
    - `state_lines.rs:281-311`, cases 1 and 3, repeat `bad/state-lines.concept:49-60`. Drop one copy (−20 lines).
    - `check_containment.rs:124-220`: seven tests share one shape (state, then diagnostics and `containments`). One table saves about 40 lines.
    - `check_uniques.rs`: the three repeated-unique tests can be one table (about −20 lines).
    - Below the brief's own bar (a member type named `People`):
      - `a_member_type_owned_by_a_later_set_does_not_count_as_rejected`;
      - `subsets_with_the_same_written_words_can_have_different_parents`;
      - the second case of `a_rejected_set_does_not_hide_an_unknown_subset_of_a_kept_set`.

      Deleting them saves about 50 lines.

12. **test: `no_panic.rs`**
    - **Measured:** the three example-mutation tests take about 0.11 s each (176 reads); the two random tests take 0.01–0.02 s.
    - **Proposal:** fold the three into one loop that loads the examples once (about −25 lines). `0..8` → `0..4` would halve the time.
    - **Risk:** none of my mutants was caught by `no_panic` alone, so I have no evidence either way on what the extra cases find. I would keep the count.

## Design note

`a set of Address` (a singular written by mistake) silently yields the value type `Addres`. A warning when the stem is not otherwise used might be worth considering.

## Size estimate

- **`src`:** about 3,270 lines after items 7–9 and the fixes.
- **`tests`:** about 3,000 lines after items 10–12.

The repository was not modified; all scratch work is under `/tmp/review-fable-r3/`. An untracked `notes/advisors/10-independent-review/3-responses.md` appeared during my session; it is not mine and I did not read it.
