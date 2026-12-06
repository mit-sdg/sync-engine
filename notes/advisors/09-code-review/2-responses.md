# Code review, round 2: responses

Responses to `2-brief.md` (commit `1c68566`), saved verbatim.

---

## GPT-6.2 Astra

---

Reviewed `1c68566` by tracing inputs through `spec::read` and checking the regression tests. I did not run Cargo or change files. The revised resolver preserves the qualifier in `Verified People (Person)`, and the malformed-header fix lets independent state syntax errors through. The most consequential remaining issues are one valid field reference that fails and one independent error that recovery hides.

1. **Bug — A derived field name can lose Unicode equivalence.** Under `a set of Notes with`, write `a J̌` followed by `unique ǰ`. Lowercasing uppercase `J` plus combining caron produces lowercase `j` plus combining caron. The written reference normalizes to the single character `ǰ`. The comparison fails with `UnknownUniqueField`. Normalize the completed inferred field name to NFC after lowercasing and joining its words. **Risk:** preserve original source coordinates. Add a test that checks both the resulting field name and its recorded uniqueness constraint. [fields.rs:282](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/fields.rs:282) · [grammar.rs:177](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/grammar.rs:177)

2. **Bug — A rejected declaration hides an unrelated typo on a valid set.** Declare `a set of Reviews`, then `a set of Reports (Review)`, then a Notes field `a Featured Review`. The second declaration correctly gets `DuplicateMemberType`. The checker silently drops the field because `Review` appears in `rejected`, even though it resolved to the valid Reviews set. Fixing Reports then reveals the previously hidden `UnknownSubsetMember`. Once the parent resolves, diagnose its missing qualifier. Consult `rejected` only when the parent lookup itself fails. **Risk:** retain suppression for references whose parent genuinely failed to bind. [types.rs:42](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/types.rs:42) · [names.rs:137](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/names.rs:137)

3. **Bug — Copying a declaration produces a cascade for its classification values.** Duplicate an entire `a set of Notes with` block containing `a Status is Open or Closed`. The result is `DuplicateDeclaration` plus two `SharedStageValue` errors. Removing the copied block fixes all three. When collecting classifications from a duplicate block, retain previously unseen stages for later references and treat an already registered stage from the copied field as accounted for. **Risk:** two independently named fields in an accepted block that claim the same stage still deserve a collision diagnostic. The existing duplicate-block tests use classifications absent from the original block and miss this case. [classifications.rs:9](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/classifications.rs:9) · [classifications.rs:110](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/classifications.rs:110) · [check_names.rs:102](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/check_names.rs:102)

4. **Bug — An unknown section contributes its body to the preceding section.** After a valid `state`, add a left-margin `appendix` containing an indented `a set of Ghosts`, then resume with `actions`. The reader reports `UnknownSection` but adds Ghosts to the partial schema. If the appendix contains ordinary prose, it produces spurious state syntax errors instead. Close the current section at every left-margin heading. Skip the body of an unrecognized heading until the next heading. **Risk:** keep the existing one-edit recovery so a body under `State` still parses as state. [layout.rs:170](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/layout.rs:170)

5. **Bug — Classification diagnostics discard the repaired continuation positions.** Write `a Status is Open,` followed by an indented `Closed, or Open`. The written tree has the correct position for the second `Open`, but `RepeatedClassificationValue` points at the beginning of the field. Use `repeated.at`. Likewise, keep the `Name` when binding each distinct stage so a shared-value error can identify the conflicting token. **Risk:** leave `StageDeclaration` pointing at the incompatible subset declaration. Add an assertion for the emitted diagnostic alongside the existing written-tree position test. [classifications.rs:42](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/classifications.rs:42) · [state_syntax.rs:28](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/state_syntax.rs:28)

6. **Simplify — Handle the header while consuming the first content line.** The reader peeks, records an indented header’s line number, scans prior diagnostics, discards the header, then consults that state again after reading every section. With exactly two leading spaces, the author gets a missing-header hint suggesting the header already on screen. Handle the candidate once and give the specific repair, “Move `concept Publishing` to the left margin.” **Estimated saving:** 10–15 lines. **Risk:** preserve single diagnostics for odd indentation, jumps, and tabs, and continue reading state syntax after a bad header. [layout.rs:152](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/layout.rs:152) · [sections.rs:125](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/sections.rs:125)

7. **Simplify — Resolve the subset parent once in `bind_subset`.** The function tests `Some(set)` to detect duplicates, handles the singular diagnostic, then unwraps the same lookup again for insertion. Handle the missing-parent case first, then use the resolved index for duplicate detection and insertion. **Estimated saving:** 5–10 lines. **Risk:** preserve the current behavior for an explicit singular on an unknown parent and the single diagnostic for a duplicate declaration. [names.rs:195](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/names.rs:195)

8. **Test — Share the qualified-collection regression fixture.** Two adjacent tests construct the same People subset and assert the same complete field type. Only `(Person)` differs. Run both spellings through one table-driven test, with the spelling in the assertion message. **Estimated saving:** 18–22 test lines. **Risk:** keep the mismatched-singular test separate because it checks a different result and a precise diagnostic location. [check_fields.rs:208](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/check_fields.rs:208)

**Top five**

1. Normalize inferred field names after lowercasing.
2. Report missing qualifiers whenever the parent set resolved successfully.
3. Suppress stage-collision cascades from copied declarations.
4. Prevent unknown-section bodies from entering the state schema.
5. Report classification conflicts at the offending value’s physical location.

I would skip a third general review. A focused verification of these inputs after the fixes would be worth more, especially checking that recovery both suppresses dependent errors and reports independent ones.

---

## Opus 5.5

# Round 2 review of the `spec` crate at `1c68566`

All tests pass (`~/.cargo/bin/cargo test`).

## Round-1 fixes I checked

All of these are done correctly:

- the explicit singular now keeps the qualifier (`types.rs:83-109`);
- modifiers have one fixed order;
- classification lists need a final `or` and `unique` lists a final `and`;
- positions on wrapped classifications come from the position table, and grandchildren are reported;
- non-space indentation is reported;
- classification type names that collide are reported;
- repeated uniques and repeated containment sentences are reported;
- a malformed header no longer hides state syntax errors.

## Ranked findings

**1. Bug: a stage collision gives one message per value, and repeated blocks count twice**
- **Where:** `check/classifications.rs:83-87` and `:104-114`
- **Problem:** `bind_stage` reports `SharedStageValue` once for every value that collides. `classifications::collect` also walks duplicate blocks and duplicate fields, which `fields::check` skips. So one mistake gives several messages:
  ```text
  a set of Items with
    a Status is Draft or Published
    a Status is Draft or Published     ← DuplicateField + 2× SharedStageValue
  ```
  ```text
  a set of Items with
    a Status is Draft or Published
  a set of Items with                   ← DuplicateDeclaration
    a Status is Draft or Published     ← + 2× SharedStageValue
  ```
  ```text
  a set of Items with
    a Status is Open or Closed
    a Phase is Open or Closed          ← 2× SharedStageValue for one line
  ```
  The only existing test (`check_subsets.rs:345`) shares a single value, so it cannot catch this.
- **Proposal:**
  1. Keep a local `Vec<(usize, String)>` of the (set, field name) pairs already collected, and skip a classification line whose pair is already there. The first two cascades then disappear, and a real conflict between two different fields is still reported.
  2. Report at most one `SharedStageValue` per line, naming the first value that collides, and still bind the values that don't collide.
- **Size:** about 6 lines added.
- **Risk:** low.

**2. Simplify and fix: the header handling in `layout.rs`**
- **Where:** `layout.rs:156-168`, `:180`, `:199-208`
- **Problem:** `header_indent_reported` decides whether to report a missing header by scanning the diagnostics already collected for one on the same line. The result is still inconsistent:
  - A two-space header gives `MissingHeader`, worded "does not start with a concept header", although it does.
  - In every indented case, `concept` stays `None`, so the checker never runs.

  `sections.rs:125-136` locks this behavior in with tests.
- **Proposal:** The first non-blank line is the header candidate whatever its indentation. `read_lines` reports any indentation on that line (for example, start its depth check at `-1`, or add a `first_line_indented` message), so there is exactly one message from one place. Then `indented_header` and `header_indent_reported` go away, and an indented header is parsed and the concept is checked.
- **Lines saved:** about 18.
- **Risk:** the expected kinds in that test change.

**3. Simplify: `check/fields.rs`**
- **Where:** `fields.rs:219-222`, `:234-277`, `:337-400`
- **Problem:** `PendingUnique` exists only to keep `unique` modifiers and `unique` lines in source order. Source order only changes which of two repeated uniques gets the `RepeatedUnique` error, not whether one does.
- **Proposal:**
  1. Call `record_unique` for a modifier right in the field loop, and resolve `unique` lines after the loop. That deletes `PendingUnique`.
  2. Move the body of the `Line` arm (`:356-396`) into a `fn unique_line(&mut self, line, block, scope)`, so `check_uniques` is a five-line loop and the nesting drops by three levels.
- **Lines saved:** about 20.
- **Risk:** `RepeatedUnique` may land on the other of the two lines.

**4. Simplify: `check/names.rs`**
- **Where:** `names.rs:119-171`, `:190-219`
- **Problem:** `collect` builds `(declaration, Option<Scope>)` pairs and then matches on `words` a second time to decide what the `scope` means. `bind_set` uses a `match` in which one arm pushes the set and `return`s, while the other arms produce the error.
- **Proposal:**
  - Use `let mut scopes = vec![None; declarations.len()]` with two plain loops: sets first, then the implicit parameter sets, then singletons and subsets.
  - In `bind_set`, write the checks as a series of early-return errors, with the push at the end.
  - Delete `schema.parameters.contains(name)` from `classifications.rs:70`: every parameter already has a set whose member is that parameter, so the sets check covers it. Also delete its test (`check_subsets.rs:439`).
- **Lines saved:** about 20.
- **Risk:** none.

**5. Simplify (round 1, half applied): message constructors**
- **Where:** `errors/mod.rs:137-155`, plus 38 `Some("…".into())` calls in `errors/*.rs`
- **Problem:** There is now one constructor, but its hint is still an `Option`. Only `internal` lacks a hint.
- **Proposal:** Use `error(kind, at, message, hint: impl Into<String>)`, and have `internal` build its `Diagnostic` directly. Also rename `errors/rules.rs`: in SSF, "rules" means `Rule:` lines. Merge it into `checking.rs`, or call it `uniques_and_containment.rs`.
- **Lines saved:** about 40, because rustfmt spreads each `Some(…)` over three lines.
- **Risk:** none.

**6. Risk from the recovery policy: a schema with errors can contradict itself**
- **Where:** `classifications.rs:59-67`, `lib.rs:32`
- **Problem:** Suppose `Items` has `a Status is A or B` and `Notes` has `a Status is C or D`. The `Notes` field still gets `Classification("Status")`, and its stages are `C` and `D`, while `Status`'s values are `A` and `B`. That is fine for the editor. But anything downstream that uses the schema must not trust it.
- **Proposal:** Add one line to the doc comment on `Reading::schema`: "consistent only when there are no errors."
- **Risk:** none.

**7. Bug (small): deeper continuation lines are dropped without a message**
- **Where:** `state.rs:199-201`
- **Problem:** Grandchildren of a wrapped classification are reported, but their own children are dropped silently. This only matters after an error has already been reported in that area.
- **Proposal:** Report `unexpected_indent` once, at the first nested line of any depth (a small recursive "first descendant" helper), or leave it as it is.
- **Risk:** none.

**8. Tests**
- **Overlap:** `state_syntax.rs` overlaps `state_lines.rs`:
  - `nothing_is_indented_under_*` appears four times;
  - wrap-after-`is` versus continuation positions;
  - `columns_count_characters_not_bytes` versus the NFC column test.

  Merge them into `state_lines.rs`, and turn the four "nothing is indented" tests into one table. About 50 lines.
- **Collision tests:** the three classification-collision tests (`check_subsets.rs:388-450`) can be one table, and the parameter case goes away (item 4). About 30 lines.
- **`no_panic.rs`:** `random_state_lines_never_panic` and `mutated_example_lines…` reach the checker. `random_files_never_panic` mostly exercises layout errors, so it can shrink to a few hundred cases. That makes the suite faster without saving many lines.
- **Missing tests:** the three inputs in item 1; a duplicate set declaration whose block has a classification; a two-space indented header being parsed (after item 2).
- **A test that settles an open question:** `check_subsets.rs:468` (`…inherits_only_the_top_level_set_fields`) fixes behavior that is waiting for the lead designer. Add a comment that says so, so nobody reads it as a decision.

## Top five
1. Fix the stage cascade: one message per line, and skip classifications already collected from repeated blocks or fields.
2. Make the first line the header whatever its indentation, and report its indentation once (deletes the diagnostics scan).
3. Delete `PendingUnique` and move `unique_line` out of `check_uniques` (about 20 lines).
4. Use a mandatory hint in `error`, and rename `errors/rules.rs` (about 40 lines).
5. Merge `state_syntax.rs` into `state_lines.rs` and turn repeated tests into tables (about 80 test lines).

## Would a third round be worth it?

Not a full one. The structure is now right: one index per block, one pass per block, and one way of avoiding repeated errors. What remains is local, about 100 lines of `src/` and 100 lines of tests. A narrow check of items 1 and 2 after they land would be enough.

---

## Fable 5.2

# Code review, round 2: `spec` crate at `1c68566`

The test suite passes for me (137 tests). The bugs below are traced by reading, not executed, because I may not create scratch files. Line numbers are file-relative.

**Round-1 fixes:** the ones I raised all look right: collection elements, the first-line jump, lines under a value field, modifier order, non-space indentation, classification type collisions, wrapped-classification positions and the no-panic test.

## Ranked findings

**1. bug: a repeated declaration that repeats its classification gives one error per value** (`check/classifications.rs:9-23,111-114`; `check/names.rs:104-107,150-157,202-213`)
- **Problem:** a repeated set, singleton or subset keeps the first one's scope, and classifications are collected from every block. The likely copy-paste case therefore reports the duplicate plus `SharedStageValue` for each value.
  ```text
  a set of Items with
    a Status is Draft or Final
  a set of Items with
    a Status is Draft or Final      ← DuplicateDeclaration, then SharedStageValue twice
  ```
- **Related:** two classifications sharing two values give two `SharedStageValue` messages at the same position.
- **Proposal:** give `Block` a `repeated` flag set in `names.rs`. Collect a repeated block's classifications into a throwaway diagnostics list, so its stages are still kept but silent. Report `SharedStageValue` once per line, for the first shared value.
- **Saves:** the flag also replaces the `scopes` hash set in `fields.rs:14-20` and the `Hash` derive on `Scope`.
- **Risk:** none found; the existing "first block only" tests still hold.

**2. bug: a byte-order mark breaks the header** (`layout.rs:149`)
- **Problem:** U+FEFF is not whitespace, so a file saved with a BOM (common on Windows) has a first line starting with it and reports `MalformedHeader` on a correct header.
- **Proposal:** strip one leading U+FEFF in `layout::read`.
- **Risk:** none.

**3. bug and simplify: an indented header turns off the checker** (`layout.rs:153-168,180,199-208`)
- **Problem:** with two spaces before `concept`, the message is "The file does not start with a concept header", the line is discarded, `concept` is `None`, and nothing is checked. Fixing the space then reveals every check error. The code needs a peek loop, two flags and a scan of earlier diagnostics by line number to do this.
- **Proposal:** handle it in `read_lines`: the first non-blank line is reported if indented ("the first line starts at the left margin") and read at depth 0. `read` then needs no header special case, and the header is parsed normally.
- **Saves:** about 20 lines.
- **Risk:** `an_indented_header_gets_one_diagnostic` changes; it currently asserts `concept.is_none()` and four different kinds.

**4. simplify: order the blocks once, in `names.rs`** (`names.rs:41-63,80-92`; `fields.rs:16-20,31`)
- **Problem:** `collect` builds a list of `(declaration, Option<Scope>)` pairs, then maps it again. `fields::check` then partitions blocks into parents and subsets and chains them back.
- **Proposal:** two plain loops in `collect`: the first pushes a `Block` for each set, the second for each singleton and subset. Blocks then arrive with sets first, which is all `fields` needs. Diagnostics are sorted at the end and `value_types` is already in schema order, so nothing else depends on block order.
- **Saves:** about 20 lines, and the tuple list.
- **Risk:** none found.

**5. simplify: check "a declared stage must use `a set of`" from the block side** (`classifications.rs:25-31,91-99,118-126`)
- **Problem:** `blocks` is threaded through `collect_block` and `bind_stage` only so one arm can search for the block whose scope matches a subset index, to get a position.
- **Proposal:** after stages are bound, one loop in `collect`: for each `Scope::Subset` block whose subset is now a `Stage` and whose count is not `Set`, report at the qualifier. `bind_stage` just converts.
- **Saves:** about 12 lines and a parameter on two functions.
- **Risk:** none.

**6. simplify: fewer types in `fields.rs`** (`fields.rs:65-91,199-261`; `types.rs:7-10`)
- **Problem:** the module has five helper types (`FieldScope`, `CheckedBlock`, `PendingUnique`, `Checker`, and `Types` inside it).
- **Proposal:**
  - Fold `Types`' two fields into `Checker`; `resolve` and `element` become its methods.
  - Record a modifier's uniqueness when its field is accepted, and keep only `Vec<&UniqueLine>` for after the loop. `PendingUnique` and its `Modifier` arm go.
- **Saves:** about 25 lines and two types.
- **Risk:** `uniques` order becomes modifiers first, then lines, so `unique_lines_and_modifiers_keep_their_order_in_a_set` changes. When a line and a modifier repeat each other, the line is the one flagged.

**7. bug, low: the flat `rejected` list suppresses too much, and misses one case** (`names.rs:138-139`; `types.rs:55`)
- **Too much:** a rejected set's member type goes on the list even when a kept set owns it.
  ```text
  a set of Items
  a set of Posts (Item)      ← DuplicateMemberType; "Item" is now rejected
  a set of Notes with
    a Trusted Item           ← no such subset, but no message
  ```
  Push the member only when no kept set has it.
- **Missed:** `a set of Verified Usrs` followed by a field `a Verified User` still gives two errors, because a dropped subset declaration leaves nothing on the list.
- **Risk:** none.

**8. bug, low: small leftovers**
- `state.rs:108-110`: every line nested under a classification continuation is reported, where `no_block` reports only the first. Call `no_block(child, …)`.
- `containment.rs:102`: `a Trusted User is Trusted` is accepted and recorded with no warning.
- `classifications.rs:70`: `schema.parameters.contains(name)` is redundant, since every parameter already has a set with that member type.
- `layout.rs:37-38,47-54`: blank lines are filtered before the tree is built, so their depth is unused and the comment about blocks is stale.
- `names.rs:240-254`: `collection()` and `singleton()` exist to split `Count`. A `Count::Many(Collection)` variant in `written.rs` would remove one of them.

**9. test: gaps and layout**
- **Missing:** a repeated set, singleton and subset whose second block repeats the first's classification (item 1); a file starting with a BOM (item 2); two shared stage values on one line; the over-suppression case in item 7.
- **Layout:** the eight classification tests live in `check_subsets.rs` (485 lines); a `check_classifications.rs` would match the module. `state_lines.rs` and `state_syntax.rs` test the same module and could be one file.
- **Repetition:** I found little. The tests are now one rule each and short, and the growth is mostly new cases.

## Round-1 proposals not applied

Nothing I would press. Dropping a set with a missing singular and listing its words is a reasonable alternative to keeping it. A broken header still hides checker errors, which item 3 narrows to genuinely malformed headers.

## Top five

1. Mark repeated blocks and silence their classification errors; report shared stage values once per line.
2. Strip a leading byte-order mark.
3. Recover an indented header in `read_lines`, so the checker still runs and the header bookkeeping goes.
4. Build blocks in two loops in `names.rs`, sets first, and delete the partition in `fields.rs`.
5. Check stage declarations from the block side, and trim `fields.rs` to three helper types.

## A third round

Not a full one. Items 1–3 are the only ones that change behaviour, and the rest saves about 80 lines. A short check of those three fixes would be enough. After that, the first consumer of the schema (code generation) will show more about what is wrong with its shape than another read of this crate.
