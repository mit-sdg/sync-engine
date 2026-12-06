# Code review, round 3: responses

Responses to `3-brief.md` (commit `1af2307`), saved verbatim.

---

## GPT-6.2 Astra

---

I found two remaining classification-recovery bugs by tracing inputs through `spec::read` at `1af2307`. I did not run the tests or change files.

1. **Bug — A duplicate field name can hide a distinct classification.** In `Notes`, declare `a flag Status is Open or Closed`, then `a flag Visibility is Hidden or Visible`. In another set, add `a Hidden Note` and `a Visibility`. The checker reports `DuplicateField`, but it also reports `UnknownSubsetMember` for `Hidden Note` and silently treats `Visibility` as an opaque value type. Renaming the second `flag` resolves all three effects. The collector skips the entire second classification as soon as its field name matches. Restrict that shortcut to equivalent classifications. For a different type or value list, retain the type and nonconflicting stages for recovery while letting the fields pass report the duplicate name. [classifications.rs:60](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/classifications.rs:60) · [types.rs:22](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/types.rs:22)

2. **Bug — Copying an inherited classification still produces two errors.** Declare `a Status is Open or Closed` under `a set of Notes with`, then repeat that line under `a set of Pinned Notes with`. The collector sees distinct set and subset scopes and reports `SharedStageValue`. The fields pass recognizes the inherited `status` and reports `DuplicateField` for the same copied line. When identifying equivalent classifications, include the top-level parent’s fields in the subset’s lookup, just as the fields pass does. Test both declaration orders and retain the existing sibling-subset case, where identical field names are legitimate. [classifications.rs:61](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/classifications.rs:61) · [fields.rs:105](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/fields.rs:105)

---

## Opus 5.5

# Round 3 check of the `spec` crate at `1af2307`

All 139 tests pass. Every fix I raised in round 2 is in place:

- **Stage cascades:** the three inputs from round 2 now each give one message.
- **Indented header:** the first line is read at depth 0 with a single `IndentedFirstLine` error, and the concept is checked.
- **Unknown sections:** the body under an unknown heading is skipped, along with its diagnostics.
- **The `rejected` list:** it is consulted only when a lookup fails, and member types owned by a kept set are filtered out.
- **Classification positions:** messages now point at the value itself.
- **Derived field names:** they are normalized (NFC).
- **Self-containment:** reported and not recorded.
- **Continuation lines:** `no_block` is called on each one.

I found two problems: one cascade the item-1 fix doesn't cover, and one smaller one that was already there before round 2.

**1. Bug: a subset repeating its set's classification still gives two messages**
- **Where:** `check/classifications.rs:60-70`
- **Problem:** The fix records a classification under its own block's scope. But a subset block inherits its set's field names (`fields.rs` reports `DuplicateField` against `set_names`), while `collected` treats `Scope::Set(s)` and `Scope::Subset { set: s, .. }` as unrelated. So the subset's line is collected again, and binding its stages fails.
- **Input:**
  ```text
  a set of Items with
    a Status is Draft or Published
  a set of Flagged Items with
    a Status is Draft or Published     ← DuplicateField + SharedStageValue
  ```
  The same happens when the subset block is written first: `DuplicateField` lands on the subset's line and `SharedStageValue` on the set's line, because `collect` sorts blocks by position.
- **Proposal:** For a `Subset { set, .. }` scope, also skip the line when `(Scope::Set(set), name)` is already in `collected`. To cover the case where the subset is written first, process `Scope::Set` blocks before subset blocks, which is the same order `fields.rs` uses. Keep only the "first written classification supplies the value order" rule tied to position. Sibling subsets still conflict, which is correct.
- **Size:** about 5 lines added, plus a test with both orders.

**2. Bug (small, not new): a misspelled first section with no header**
- **Where:** `layout.rs:153-158`, `:170-175`
- **Problem:** If the file has no header and its first line is a near miss of a section keyword, that line is taken as the header. Every line under it then gets its own `LineOutsideSection`.
- **Input:**
  ```text
  purpse
    Lets authors share drafts.
    Readers see only published ones.
  principle
    …
  ```
  This gives `MalformedHeader`, `LineOutsideSection` twice, and `MissingSection` for `purpose`.
- **Proposal:** Take the first line as the header only if `near_section` finds no match for it, so a near miss is read as the section it is closest to. Separately, report `LineOutsideSection` once per run of lines rather than once per line.
- **Risk:** low.

**Simplifications:** none worth 10 lines or more. The checker is in good shape: `src/` is now 2,883 lines, against 3,266 when round 1 started.

---

## Fable 5.2

# Code review, round 3: check of round 2's fixes at `1af2307`

The suite passes for me (139 tests). I checked the fixes by tracing my round-2 inputs through the new code, not by running them.

**Fixed as intended:** all the items I raised (1–4, 8 and 9), plus item 5, which I also traced. I found no regressions. Two cascades remain, neither of them new, and both are small.

## Findings

**1. bug: a subset that redeclares its set's classification still gets two messages** (`check/classifications.rs:60-70`)
- **Problem:** the skip is keyed on (scope, field name), and a subset's scope differs from its set's. The line gets `DuplicateField` from `fields.rs` (inherited name) and `SharedStageValue` from here.
- **Input:**
  ```text
  a set of Items with
    a Status is Draft or Final
  a set of Flagged Items with
    a Status is Draft or Final     ← DuplicateField and SharedStageValue
  ```
- **Proposal:** for a `Scope::Subset { set, .. }`, also skip when `(Scope::Set(set), name)` is already collected. To make that independent of source order, loop over `names.blocks` as they come (sets first) and delete the sort at lines 14-15.
- **Risk:** a type's value order then comes from a set's block before a subset's. That only matters when two lines of the same type list their values in different orders.

**2. bug: every indented line before the first section gets its own message** (`layout.rs:169-174`)
- **Problem:** forgetting the `purpose` keyword reports `LineOutsideSection` once per line, plus `MissingSection`. This predates round 2, but the skipping mechanism added for unknown sections now makes it a one-line fix.
- **Input:**
  ```text
  concept Example [Item]
    Let an item be prepared in private,
    made public, and later withdrawn.

  principle
  ```
- **Proposal:** after the first `LineOutsideSection`, set the same flag that skips an unknown section's body (and rename it, for example `skipping`).
- **Test gap:** no test mentions `LineOutsideSection` at all.

## Simplifications

None that clears the ten-line bar.

## Verdict

Nothing here blocks moving on. Both items are small enough to fix in passing, and I would not run a fourth round.
