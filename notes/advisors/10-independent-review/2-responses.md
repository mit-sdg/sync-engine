# Independent review, round 2: responses

Fresh reviewers, commit `b745fc7`, brief `brief.md`. Saved verbatim.

---

## GPT-6.2 Astra

---

I reviewed `b745fc7`. All 126 existing tests passed. I reproduced findings 1–5 through `spec::read` in a scratch project.

1. **Bug — A compound uniqueness constraint cannot name the derived field `and`.** Under `a set of Notes with`, write `an And`, `a Title`, and `unique title and and`. The schema contains both fields, but the constraint gets `UnrecognizedLine` and is lost. The grammar excludes `and` even after it has consumed the conjunction, where the next word unambiguously names a field. Allow it in that position. Keep the existing malformed `unique and` fixture and add an assertion for the recorded pair `["title", "and"]`. **Saves** no lines expected. **Risk** is low if the comma-list and missing-conjunction cases stay covered. [concept.pest, line 43](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/concept.pest:43)

2. **Bug — A duplicate field can hide a type collision on a later, independent declaration.** Under `a set of Items with`, write `a flag Text` and `a flag Item is Low or High`. Then declare `a set of Notes with` containing `an Item is Low or High`. The only diagnostic is `DuplicateField`. The first classification quietly registers `Item`, and the later declaration skips the member-type collision check because the classification already exists. Removing the duplicate line makes `ClassificationTypeCollision` appear on the unchanged `Notes` field. Report the collision at the first classification declaration eligible to emit it. **Saves** no lines expected. **Risk** is moderate because duplicate fields must still contribute their types and stages quietly. [classifications.rs, line 124](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/classifications.rs:124)

3. **Bug — A field can attach to a declaration across a section heading.** I ran this fragment between the required `principle` and `actions` sections:

   ```text
   state
     a set of Items with
   state
       a Title
   ```

   The reader reports `DuplicateSection` and `IndentationJump`, puts `title` on `Items`, and misses `EmptyWith` on the first declaration. Every left-margin heading ends the preceding section. Build the indentation tree separately for each occurrence of `state`, then append the resulting top-level entries. **Saves** no lines expected. **Risk** is moderate because repeated sections must retain source order. [layout.rs, line 197](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/layout.rs:197) · [lib.rs, line 68](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/lib.rs:68)

4. **Bug — An explicitly chosen singular triggers the implicit-singular warning.** Declare `a set of Categories (Categorie)`, then `a Limits with` containing `a Category`. The reader emits `ImplicitSetSingular` and suggests changing the expressly chosen member type. The checker infers omission by comparing the member to the plural minus `s`. Consult the written declaration’s `singular` instead. Add this as the negative case beside the existing `Categories` warning test. **Saves** no lines expected. **Risk** is low and confined to warning selection. [warnings.rs, line 50](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/warnings.rs:50)

5. **Bug — A malformed implicit field produces a second error at its use.** Under `a set of Notes with`, write `a Title !` followed by `unique title`. This produces `UnrecognizedLine` and `UnknownUniqueField`. Removing `!` clears both. Recovery remembers the literal `Title`, while the field would be named `title`. When a malformed line has a recognizable field prefix, retain its derived name for failed lookups. Test `unique title and missing` so the independent unknown name still gets reported. **Saves** one cascading diagnostic per affected reference. **Risk** is moderate if recovery guesses field names from arbitrary prose. [fields.rs, line 102](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/fields.rs:102)

6. **Test — Run the existing mutation cases concurrently.** In a scratch copy I kept the seeded generation, deduplication, case labels, and assertions intact, collected the resulting mutation cases, and split their reads among four scoped workers. Across seven alternating runs, median wall time for the entire `no_panic` binary fell from **313 ms to 140 ms**. Keep the 13 integration binaries. This improvement is inside one test and preserves the exact inputs. **Saves** 173 ms locally. **Risk** is modest extra memory for the batch, with smaller gains on fewer cores. [no_panic.rs, line 151](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/no_panic.rs:151)

7. **Simplify — Resolve a section heading directly to `SectionName`.** The reader converts the five variants to strings, searches for a near spelling, then searches again to turn the returned string back into a variant. A single `SectionName` lookup can return the matching variant for both header detection and section parsing. Comparing its keyword with the original text then determines whether to emit `UnknownSection`. Preserve the existing Unicode edit-distance helper. **Saves** roughly 10 lines and the string-to-variant round trip. **Risk** is low with the existing heading recovery tests. [layout.rs, line 129](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/layout.rs:129) · [hints.rs, line 48](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/hints.rs:48)

8. **Delete — Remove `actions_are_kept_as_written_for_now`.** It checks the same two-line action text and relative indentation already asserted by the unknown-section test using the same `COMPLETE` fixture. That assertion would fail if raw indentation or line joining broke. **Saves** 9 lines and one full concept read. **Risk** is low. [sections.rs, line 98](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/sections.rs:98) · [retained assertion, line 202](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/sections.rs:202)

**Verdict: NOT HAPPY.** A valid compound constraint is lost, and the recovery paths both hide independent errors and introduce secondary ones.

**Size estimate:** about 3,200 lines of `src` and 3,000 lines of Rust tests, including regression cases. The clearest measured saving here is test time.

---

## Opus 5.5

I found three confirmed bugs, so the verdict is **NOT HAPPY**. Each bug is either one mistake giving several messages, or an independent mistake that gets no message. The test suite passes. I ran every bug input through `spec::read` from a scratch crate under `/tmp/review-opus-r2/` and made no changes to the repo.

## Ranked findings

**1. Bug: a broken classification line causes extra errors everywhere its values are used**
- **Where:** `check/names.rs:48` collects rejected words only from top-level unrecognized lines. `check/types.rs:41–58` and `check/containment.rs:56–74` never compare the qualifier or the target against that list.
- **Problem:** `01-parsing.md` says the checker treats an unrecognized line's words as names that failed, so they should give no "unknown name" errors. A classification line inside a block with a missing `or` is the most likely line to break, and it is the line that creates the stages, so every later use of a stage is reported again.
- **Input (ran):**
  ```
  a set of Items with
    a Status is Draft, Published
  a set of Reviews with
    a Draft Item
  a Draft Item is Published
  ```
  This gives `UnrecognizedLine`, plus `UnknownSubsetMember`, `UnknownContainmentSubject` and `UnknownContainmentTarget`: four errors for one mistake.
- **Proposal:**
  - In `names::collect`, also walk the members of each declaration, recursively, and add the words of `Member::Unrecognized` lines to `rejected`.
  - In `resolve` (two words) and in `containment`, skip the error when the qualifier or the target is in `rejected`.
- **Risk:** low. `02-checking.md` says "a `Trusted Item` is always an error" when the set exists. That sentence covers rejected *set declarations*, which is the declined case, and this fix leaves it alone. The lead designer may still want to confirm which of the two notes wins.

**2. Bug: a failed wrapped classification gives one message per line**
- **Where:** `state.rs:20–31` and `state.rs:60–67`. When the wrap fails, `unrecognized()` reads the continuation lines again as member lines.
- **Input (ran):** `a Status is` / `  Draft, Published` (missing `or`) gives `UnrecognizedLine` at 8:5 and again at 9:7. At the top level the same happens at 7:3 and 8:5.
- **Proposal:** when the line ends in ` is` or `,` and has children (so a wrap was tried), report only the first line. Run `no_block` on each continuation line instead of `member`.
- **Saves:** about 0 lines.

**3. Bug: a set name in a containment subject hides two independent mistakes**
- **Where:** `check/containment.rs:35–48`. After `ContainmentSetName` it returns early, although the set is known.
- **Input (ran):** `a set of Items`, `a set of Published Items`, `a Bogus Items is Nope` gives only `ContainmentSetName`. The unknown qualifier `Bogus` and the unknown target `Nope` are never reported. The hint even suggests `a Bogus Item is Nope`, which will fail on the next run. `02-checking.md` says the qualifier and the target are checked independently.
- **Proposal:** report the error, then continue with `set` bound to the set found by its plural name, and return `None` at the end so nothing is recorded.
- **Risk:** low.

**4. Test: split the mutation test so it runs about 2.5× faster**
- **Where:** `tests/no_panic.rs:151`.
- **Problem:** `mutated_example_lines_and_words_never_panic` takes 0.33 s, which is most of the test run. Its three mutations run one after another inside one test.
- **Proposal:** make three `#[test]` functions that each call `mutated(Mutation::X, seed)`. They run in parallel and keep the same number of cases.
- **Saves (ran on a scratch copy):** the `no_panic` binary drops from 0.33 s to 0.13 s; the code size is about the same.
- **Risk:** none.

I also measured two other speed-ups:
- Optimizing only dependencies (`profile.dev.package."*".opt-level = 2`) saves about 0.1 s and leaves rebuild time unchanged. It is minor, but free.
- `opt-level = 1` for the crate makes the test 5× faster, but adds about 0.6 s to every rebuild, so it is not worth it.

**5. Bug (low): syntax errors inside a `seq` field's block are never reported**
- **Where:** `state.rs:52–57`.
- **Problem:** after `SeqFieldBlock`, the child lines are not parsed at all. Not checking them is deliberate, and `only_set_fields_can_have_a_with_block` pins that. But their *syntax* errors are hidden too, while an unrecognized line's block is still read for syntax.
- **Input (ran):** `an items seq of Item with` / `  junk here` gives only `SeqFieldBlock`.
- **Proposal:** parse the children for syntax only, the way `unrecognized()` does, and discard the results.

**6. Simplify: replace the loops of mutable locals in `grammar.rs` with `child()` lookups**
- **Where:** `grammar.rs:73–95` (`declaration`) and `grammar.rs:105–148` (`field`).
- **Problem:** both functions loop over every child pair and fill five to nine mutable locals. `containment()` already uses `child()` lookups instead.
- **Proposal:** for example `optional: child(&pair, Rule::optional).is_some()`, `with: child(&pair, Rule::with).is_some()`, `words: names(child(&pair, Rule::type_words)?, at)?`. The singular or classification `type_name` is always a direct child, so `child()` finds it unambiguously.
- **Saves:** about 15 lines and the "last assignment wins" bookkeeping.
- **Risk:** low; the snapshots cover it.

**7. Test: remove one redundant test**
- `check_classifications.rs:381` (`repeating_a_field_does_not_repeat_its_classification`) is covered by `a_duplicate_field_still_registers_its_classification_type_and_stages`, case 1. Both fail if a duplicate field's classification stops being collected quietly in a set block.
- **Saves:** 10 lines.

**8. Test: add the failing case for finding 1**
No test covers what happens after an unrecognized line inside a block, either in the Rust tests or in `concepts/bad/`. After fixing finding 1, add the input above to `bad/classifications.concept`.

## Checked and found correct
- Every `HashSet` is used only for membership checks, so output order is deterministic.
- Diagnostics are sorted with a stable sort.
- The `partition_point(...) - 1` index in `wrapped_classification` cannot underflow.
- The byte slicing in `layout.rs` stays on character boundaries.
- Odd and tab indentation recover sensibly.
- An indentation jump on the first line or in a section does not hide later lines.

The other 9 diagnostic kinds that no Rust test names (for example `MissingWith` and `SectionOutOfOrder`) only appear in the `.expected` snapshots. They are still pinned by position and wording, so I don't count them as gaps.

## Verdict: NOT HAPPY
Findings 1, 2 and 3 are real one-mistake-several-messages or hidden-mistake bugs and should be fixed first. Findings 4 and 6 are cheap.

## Size estimate
`src` could reach about 3,150 lines. The code is already lean: beyond finding 6, I found nothing else that saves 10 lines or more without changing behaviour.

`tests` could reach about 2,850 lines at about 0.2 s. Many failing-case Rust tests repeat the kind and position that the `concepts/bad` snapshots already pin. Each such test could assert only the recovered schema, not the diagnostic list again, but that saves just a line or two per test.

## Design note
Grammatically, `values` accepts a comma before the final `or` in a list of two (`Draft, or Published`), and `unique a, and b` likewise. If a list of two should not take a comma, the grammar rule needs `(sp? ~ ",")?` only after at least one comma-separated name.

---

## Fable 5.2

# Independent review of `spec` at b745fc7

**Verdict: NOT HAPPY.** Items 1–3 are cascades where one mistake gives two or more messages; they need fixing, with the tests in item 7. Everything else is optional.

Every input marked "ran" went through `spec::read` from a scratch crate in `/tmp/review-fable-r2/`. I changed nothing in the repository. `git status` shows an untracked `notes/advisors/10-independent-review/2-responses.md`, which I did not create or read.

## Ranked findings

**1. Bug: lines indented under a non-block line are dropped unread.**
- **Where:** `state.rs:123-127` (`no_block`, called at 85, 87, 149).
- **Problem:** an over-indented field vanishes, so every reference to it gets a second message, and its own mistakes are never read.
- **Input (ran):**
  ```
  a set of Notes with
    a Title
      a Slug
    unique slug
  ```
  gives `12:7 UnexpectedIndent` and `13:12 UnknownUniqueField`. The same happens with `unique slug` in `a set of Pinned Notes with`. With `a Status is Draft or Published` as the over-indented line and `a Draft Note` elsewhere, it gives `UnexpectedIndent` and `UnknownSubsetMember`.
- **Proposal:** after reporting, read the over-indented lines as members of the enclosing block, for fields and `unique` lines. Leave `Rule:` as it is, since what follows it is prose.
- **Saves:** adds about 8 lines.
- **Risk:** the `UnexpectedIndent` snapshots change.

**2. Bug: a wrapped classification that fails gives one message per line.**
- **Where:** `state.rs:59-69`, `93-99`, `129-160`.
- **Problem:** when the joined text fails, each continuation line is read as a member and reported separately.
- **Input (ran):** `a Status is` / `Draft,` / `Published,` / `Archived` gives four `UnrecognizedLine` for one missing `or`. `a Status is` / `Draft, published, or Archived` gives two.
- **Proposal:** when the first line ends in ` is` or `,` and has lines under it, report once at the first line and do not read the children as members.
- **Saves:** adds about 4 lines.
- **Risk:** low; a separately broken line under it waits until the first is fixed.

**3. Bug: a repeated declaration's fields are unknown to `unique` lines.**
- **Where:** `fields.rs:35` (only `declarations[0]` is checked).
- **Problem:** the repeated block's classifications are merged to avoid cascades, but its field names are not.
- **Input (ran):** `a set of Notes with` / `a Title`, then `a set of Notes with` / `a Slug`, then `a set of Pinned Notes with` / `unique slug` gives `DuplicateDeclaration` and `UnknownUniqueField`.
- **Proposal:** add the later declarations' field names to that block's `FieldNames.rejected`.
- **Saves:** adds about 5 lines.
- **Risk:** low.

**4. Bug: independent mistakes are hidden in blocks that are never checked.**
- **Where:** `names.rs:131,136,140,183,202,228` (dropped declarations) and `fields.rs:107-113` (the `with` block of a duplicate field).
- **Input (ran):**
  - `a set of Trusted Verified Items with` / `a Max Max Max` gives only `SubsetWordCount`.
  - `a set of Trusted Usrs with` / `a Max Max Max` gives only `UnknownSubsetSet`.
  - `a set of People with` / `an optional set of Tags` gives only `MissingSetSingular`.
  - `a Limit with` / `a Max Max Max` beside `a set of Limits` gives only `SingletonNameCollision`.
- **Proposal:** the cheap fix is one sentence in `02-checking.md` saying dropped blocks are not checked, as it already says for repeated ones. Checking them needs a scope that accepts unknown `unique` names, which is a new moving part; I would take the sentence.
- **Risk:** none for the sentence.

**5. Bug: false near-misses.**
- **Where:** `fields.rs:114` and `hints.rs:59-67`.
- **Input (ran):**
  - `a set of Optionals`, `a set of Uniques` and `an Optiona` each warn `KeywordLikeField` ("`optionals` is read as a field name. Did you mean the keyword `optional`?"). The rule is about written names; these are derived from type words.
  - Any unrecognized line containing `width`, `Width`, `Seat` or `Sets` gets a keyword hint: `a width Width !` gives "Did you mean `with` instead of `width`?", and `a Seat wth` gives "Did you mean `set` instead of `Seat`?".
- **Proposal:** warn only when `line.name` is written (drop `.or(field_words(line).first())`). In `near_keyword`, apply the one-edit test only to lowercase-initial words and keep the wrong-case test.
- **Saves:** about 2 lines.
- **Risk:** none; `width` as a field name still gets the hint.

**6. Bug (minor): two messages on one section line.**
- **Where:** `layout.rs:188-199`.
- **Input (ran):** `states` after `state` gives `UnknownSection` and `DuplicateSection` at the same position. `purpose Lets users do things.` gives `UnknownSection` and `MissingSection`.
- **Proposal:** skip `duplicate_section` when the keyword was a near miss; read a heading whose first word is a section keyword as that section.
- **Risk:** low.

**7. Test: no failing case for the cascades in items 1–3.**
- **Where:** `state_lines.rs:272-288`.
- **Problem:** `nothing_is_indented_under_a_field_without_a_block_or_a_rule` loops over two `Rule:` lines only, and the `if let` at line 281 is always true. No Rust test puts a field under a field. The snapshot case in `state-lines.concept` has no later reference, so the cascade cannot show.
- **Proposal:** add the three inputs above as one table asserting the exact diagnostic list.
- **Saves:** adds about 25 lines.

**8. Test: `no_panic.rs` is most of the run time.**
- **Measured per test:** 0.01 s, 0.11 s and 0.34 s; the suite's other binaries total under 0.1 s.
- **`random_state_lines_never_panic`:** state lines are parsed on their own, so put 20 random lines in one state section. That is 15 reads instead of 300, covers the same lines, and gives the checker more to do. I estimate 0.11 s drops to about 0.01 s; not run.
- **Weak assertion:** `assert!(reading.schema.is_some())` at line 119 cannot fail with a fixed valid header; delete it.
- **`mutated_example_lines_and_words_never_panic`:** 528 full reads. Whole-line mutations pick any line, including prose and actions that are never parsed. Restricting them to the header and state lines with 4 cases instead of 8 gives 264 reads, about 0.17 s by estimate. This trades away some random coverage.
- **Not worth it:** optimizing `pest` and `unicode-normalization` in the dev profile gave no clear gain (528 reads: 287–308 ms before, 214–265 ms after, overlapping run to run).

**9. Test: merges and deletions, about 200 lines, no rule lost.**
- `check_fields.rs:19-96`: four passing type-resolution tests become one state and one `field_types` assert (about −45).
- `check_fields.rs:155-217` and `283-293`: four unnamed-collection tests become one table (about −40).
- `common`: helpers `subset_member(set, qualifier)` and `stage(classification)` replace 12 and 6 multi-line literals (about −60).
- `sections.rs:30-62` and `98-104`: four tests that each read `COMPLETE` for one facet become one (about −20).
- Delete `a_header_needs_an_uppercase_concept_name` (`sections.rs:158`); the test at line 243 and the snapshot assert the same.
- Delete `names_may_be_in_any_cased_script` (`state_lines.rs:261`); `check_fields.rs:85`, the NFC test and the digits test cover it.
- Delete `a_singleton_cannot_declare_a_singular`; `a_repeated_singleton_still_checks_its_singular` covers the same code path.

**Simplify: nothing above the bar that keeps behaviour.** Two candidates I rejected:
- `classifications.rs:13-46`: dropping the tuple list and sort saves about 10 lines, but moves the message pinned by `a_repeated_block_cannot_claim_a_classification_before_an_earlier_line`.
- `check/mod.rs:33-72`: reusing `seen_values` for `value_types` changes the list order when a singleton follows a subset.

## Design note

`02-checking.md` says the rejected list is consulted only when the set lookup fails. So a mistyped subset declaration or classification line gives a follow-up error at every reference.

- Ran: `a set of Featured Notes wih`, then `a Featured Note`, gives `UnrecognizedLine` and `UnknownSubsetMember`.
- Ran: top-level `a Status is` / `Draft or Published`, then `a Draft Note`, gives the same pair.

This contradicts `01-parsing.md` ("no unknown name errors for them"). Consulting the list for the qualifier as well would settle it.

## Size estimate

- **`src`:** about 3,200 lines. It is near its floor; the fixes add about 20.
- **`tests`:** about 2,850 lines after item 9, with item 7 added.
