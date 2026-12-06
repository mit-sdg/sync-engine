# Independent review, round 4: responses

Fresh reviewers, commit `ca73bf6`, brief `brief.md`. Saved verbatim.

---

## GPT-6.2 Astra

---

Reviewed `ca73bf6`. All 101 tests passed. I reproduced the first four findings through `spec::read` in a scratch project. Inputs below show the contents of `state` in an otherwise complete concept.

1. **Bug — One misspelled `with` produces four errors.** In [state.rs, line 195](./crates/spec/src/state.rs#L195), the reader parses the children of an unrecognized declaration for syntax, then discards the names introduced by successfully parsed children.

   ```text
     a set of Notes
     a set of Flagged Notes wiht
       a Status is Draft or Published
     a set of Reports with
       a Draft Note
     a Draft Note is Published
   ```

   **Observed:** `UnrecognizedLine`, `UnknownSubsetMember`, `UnknownContainmentSubject`, and `UnknownContainmentTarget`. Correcting `wiht` makes all three references valid. When discarding this block, retain its classification values for failed-name recovery. A regression test should also include an unrelated unknown qualifier and require its error to survive. **Saves** three follow-on errors. **Risk** medium if suppression extends to names outside the discarded block.

2. **Bug — Indentation recovery attaches a field to the wrong owner.** [layout.rs, line 74](./crates/spec/src/layout.rs#L74) drops a shift when a line returns to the shifted line’s written depth. After a nested child, that loses the sibling relationship visible in the source.

   ```text
     a set of Notes with
         a set of Tags with
           a Label
         a Title
   ```

   **Observed:** one `IndentationJump`, but `Tags` owns both `label` and `title`. Moving the three shifted lines left together puts `title` on `Notes`. Preserve the recovered depth when dedenting from a child to its shifted parent’s written column. Keep the existing case where only the declaration moved and its immediately following field is correctly aligned. **Saves** a wrong field binding in the partial schema. **Risk** medium because those two recovery cases need distinct tests.

3. **Bug — A discarded collection contributes value types to the schema.** In [fields.rs, line 226](./crates/spec/src/check/fields.rs#L226), nested fields append to the block’s value-type list before `element?` discards the collection.

   ```text
     a set of Notes with
       a set of People with
         a Birthdate
   ```

   **Observed:** `MissingCollectionSingular`, no fields on `Notes`, and `schema.value_types == ["Birthdate"]`. The checking notes specify that `value_types` comes from the finished schema. Keep checking nested members for independent errors, but retain their value-type contributions only when the collection survives. **Saves** one spurious implementation type in this example. **Risk** low if the test checks both the schema and nested diagnostics.

4. **Bug — Pair-field shadowing misses a field declared on the element subset.** [fields.rs, line 220](./crates/spec/src/check/fields.rs#L220) discards the qualifier of a `SubsetMember`. [warnings.rs, line 106](./crates/spec/src/check/warnings.rs#L106) consequently searches only the top-level set.

   ```text
     a set of Ingredients
     a set of Chosen Ingredients with
       an Amount
     a set of Recipes with
       a set of Chosen Ingredients with
         an Amount
   ```

   **Observed:** no diagnostics. Every chosen ingredient already has an `amount`, and the pair declares a second one. The existing shadowing test uses a subset element but puts `Amount` on the base set in both rows. Carry the resolved element scope into the warning pass and check the subset and its ancestors. **Saves** one missed warning. **Risk** low if a sibling subset with `Amount` remains warning-free.

5. **Simplify — Dispatch collection fields once.** [state.rs, line 95](./crates/spec/src/state.rs#L95) repeats the guarded `Member::Field` pattern to distinguish `Set` from `Seq`. Match a collection field once, then match its `collection`. Keep the existing `self.block`, `self.stray`, and syntax-only member reads in their respective branches. **Saves** about 10–15 lines. **Risk** low. Existing tests distinguish sequences with and without `with`.

6. **Test — Cover a missing header followed by a misspelled first heading.** The [missing-header fixture](./concepts/bad/sections-missing-header.concept) starts with exact `purpose`. The [section tests](./crates/spec/tests/sections.rs) exercise recovered headings after a valid header. Neither pins the first-line decision for `purpse`. Add that spelling to the missing-header cases and require `MissingHeader` and `UnknownSection`, with no `MalformedHeader` or missing-purpose error. **Saves** no lines. It adds a failing case for an explicit parsing rule. **Risk** low.

7. **Delete — Remove the weaker failed-field recovery row.** In [state_lines.rs, line 369](./crates/spec/tests/state_lines.rs#L369), `a Title !` followed by `unique title` tests suppression. The next row uses `unique title and missing` and requires exactly the independent error for `missing` alongside the original syntax error. It also fails if suppression of `title` breaks. **Saves** four lines and one full read. **Risk** low.

**Test runtime.** I would keep the 13 binaries. `no_panic.rs` finished in 0.13 seconds here. Its generated cases were already distinct in my scratch run. The low-risk optimization at [no_panic.rs, line 66](./crates/spec/tests/no_panic.rs#L66) is to return immediately when diagnostics are empty, before collecting source lines, and defer formatting the case label until an assertion fails. That preserves every input and assertion. I did not measure a wall-clock gain.

**Verdict: NOT HAPPY.** The first two findings affect what an editor tells an author after a single ordinary mistake. My estimate, including regression cases, is about **3,350 lines of source and 3,270 lines of tests**. I see little reason to target a larger reduction.

---

## GPT-6.2 Sol (standing in for Fable 5.2, which hit its usage limit)

---

I reviewed `ca73bf6` on `rust-engine`. All 101 tests passed, and `cargo clippy --all-targets` completed cleanly. I ran each bug input below through `spec::read` in scratch. The worktree was unchanged. One search inadvertently returned a matching line from `notes/engine/tasks/`. I did not use it in the review.

1. **Bug — A failed classification wrap hides a separate syntax error.** This input reports only the malformed classification. The missing `or` and the lowercase `text` in the field line need separate fixes.

   ```text
   a set of Notes with
     a Status is
       Draft, Published
       a title text
   ```

   On a failed join, keep one diagnostic for the malformed value list and syntax-check children that begin a separate member form. **Saves** no lines. **Risk** preserve the single diagnostic for a broken list made up entirely of continuation lines. [state.rs](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/state.rs:170)

2. **Bug — A discarded collection contributes value types to the schema.** With the input below, the checker drops `produce` but lists `Title` in `schema.value_types`. I also ran a variant with `Catgory` inside and outside the discarded block, alongside `a set of Categories (Category)`. The discarded occurrence took the first-use warning from the retained field.

   ```text
   a set of Notes with
     a set of Produce with
       a Title
   ```

   Keep checking the nested block for independent errors, and commit its value-type contributions only when the collection is retained. **Saves** no lines. **Risk** preserve first-use ordering across retained blocks. [fields.rs](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/fields.rs:204)

3. **Bug — Pair-field shadowing misses fields on the element’s subset.** This reads cleanly even though every chosen ingredient already has an `amount`. The checker keeps the element’s top-level set name and loses its qualifier before checking for a shadowed field.

   ```text
   a set of Ingredients
   a set of Chosen Ingredients with
     an Amount
   a set of Recipes with
     a set of Chosen Ingredients with
       an Amount
   ```

   Carry the resolved element scope into the warning pass and inspect its fields and inherited fields. **Saves** no lines. **Risk** report once per pair field and preserve the existing warning for top-level element fields. [fields.rs](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/fields.rs:219) · [warnings.rs](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/warnings.rs:93)

4. **Bug — A misspelled heading can hide an order error.** A file with headings `purpose`, `state`, `principel`, `actions` reports `UnknownSection` for `principel`. Correcting the spelling exposes `SectionOutOfOrder` on that same line. Check order against the recovered section name on its first occurrence. **Saves** no lines. **Risk** keep repeated-heading recovery and body retention intact. [layout.rs](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/layout.rs:218)

5. **Bug — A repeated stage declaration can hide a wrong cardinality.** Under `a set of Notes with`, write `a Status is Draft or Published`. Then declare `a set of Draft Notes` and `a seq of Draft Notes` at the same level as `Notes`. The reader emits `DuplicateSubset` alone. Removing the first declaration exposes `StageDeclaration` on the sequence. Validate the count on each declaration after stages are bound. **Saves** no lines. **Risk** preserve the first binding and current block recovery. [classifications.rs](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/classifications.rs:40)

6. **Simplify — Remove the temporary `unique` line buffer.** Iterate `written_fields(members)` for the field pass, then walk `members` for `Member::Unique`. This removes the buffer and its population branch while preserving forward references and modifier-before-line ordering. **Saves** about 8 lines and one temporary collection. **Risk** low. [fields.rs](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/fields.rs:133)

7. **Test — Cover uniqueness list syntax and ordering in one test.** Add the no-final-comma case from `a_unique_line_lists_fields` to `unique_modifiers_are_recorded_before_unique_lines`, using a distinct field combination and asserting the exact stored order. The existing checker test already covers two names, a final comma, and a forward reference. **Saves** about 18 lines. **Risk** keep both comma spellings and exact field-order assertions. [state_lines.rs](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/state_lines.rs:209) · [check_uniques.rs](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/check_uniques.rs:10)

8. **Test — Pin recovery when a misspelled heading comes first.** The fixtures cover a missing header with exact `purpose` and typo recovery after a header. Neither pins their interaction. Add `purpse` as the first line and require `MissingHeader` and `UnknownSection`, with no missing-purpose diagnostic. This passed in my probe. **Saves** no lines. **Risk** low. [sections.rs](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/sections.rs:281)

9. **Delete — Drop the mutation generator’s self-test.** `an_empty_state_can_skip_unavailable_mutations` primarily asserts the harness’s `seen` count. Deleting it leaves the generated reader inputs in the other tests intact and saves about 10 lines. For a small further speedup, pass `format_args!` to `read_checked` to avoid allocating a case label for every trial. The binary took 0.12 s here, and I did not measure the proposed speedup. Keep the 13 binaries given the brief’s build measurements. **Risk** lose a direct check of the harness’s empty-state bookkeeping. [no_panic.rs](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/no_panic.rs:66) · [mutation self-test](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/no_panic.rs:190)

**Verdict — NOT HAPPY.** The five behavior findings should be fixed first.

**Size estimate.** About **3,350 lines of `src`** and **3,250 lines of Rust tests** after fixes and consolidation, with the diagnostic snapshots retained. The current counts are 3,357 and 3,272.
