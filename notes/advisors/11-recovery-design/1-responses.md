# Recovery design, round 1: responses

Responses to `1-brief.md` (commit `cd074cd`), saved verbatim.

---

## GPT-6.2 Astra

---

**1. Use minimum corrections to rank structural repairs, but change the tie-break.** At `cd074cd`, the probe reports 40 mutations with an error both on and off the edited line, plus four reported only elsewhere. The `Sessioning` example exposes a problem with the proposed ranking itself. Indent just the `Sessions` declaration one level too far:

```text
  a Limits with
    a sessionLifetime Duration
    a set of Sessions with
    a Subject
    a unique Token
```

Three readings cost one. Leave `Sessions` as an empty set field, move its declaration left, or move its following fields right as a run. “Prefer as written” selects the first and then diagnoses `unique Token` on the singleton. Among equal-cost readings, prefer a recognized form in its legal position, then an explicit `with` satisfied by children, then fewer moved lines and smaller displacement. Here that moves only `Sessions` left and preserves both owners. Give an independently complete sibling declaration with its own body stronger evidence for staying put than a bare `a Subject`.

Some ties are genuinely undecidable. `a set of Tags with` followed by `a Title` at the same depth could mean an extra `with` or an outdented field. Pick a documented default and give one diagnostic mentioning both edits. A test cannot demand the original author’s line for both histories.

Run cost makes sense for a pasted block. Count runs over significant lines and retain moved-line count for ties. A tab or odd space pays for the indentation diagnostic once. Still use distance from its observed width to rank depths. Likewise, a failed line may retain its apparent children, but moving it should have a cost, and its failure should never absorb a sibling’s syntax error.

**2. Centralize lookup and narrow the evidence for `Failed`.** Consider two lines in one block, `a label Text !` and `unique text`. Removing `!` yields a field named `label`. The unknown field `text` is an independent error that the proposed word list would silence. Across sets, a malformed classification declaring `Draft` on `Notes` should not silence an unknown `Draft User`.

Record failed **bindings** with their originating position and namespace. Where removing trailing junk or correcting a keyword gives a unique parse, extract the names that parse would declare using ordinary field-name and singular derivation. Keep explicitly named fields, derived fields, classification types, and stage values distinct. Key qualifiers by owning set and fields by block. Use NFC and exact lookup first. Allow case recovery at a damaged identifier and singular derivation at a collection declaration. Stripping `s` from every reference would conflate legitimate fields `tag` and `tags`.

Propagate failure through dependencies. A failed `Flags` binding can explain a failed `Open Flags` declaration, which can explain a later `Open Flag` reference. Check other operands independently. Preserve the existing implicit value-type rule for an otherwise unbound single type word, and keep pair-field scopes distinct from inherited subset fields. Finalize inherited visibility after classification stages have been linked and cycles checked.

**3. Keep the structural search small in ordinary files.** Read a zero-cost tree directly when possible. For recovery, score adjacent logical lines: the next depth determines whether the current opener has a child, and the two depths and observed widths determine whether a shift run continues. Store the chosen predecessor to reconstruct the tree and emit diagnostics once. SSF permits nested set fields, so “a few levels” needs a measured worst-case bound. Compare the implementation with exhaustive enumeration on tiny inputs and exercise deeply nested and wildly overindented files.

Keep both role-specific parses. `a seq of Items with` can open a top-level declaration, while a sequence field cannot own a block. Recognize wrapped classifications with physical source positions before charging line failures, including a complete prefix such as `a Status is Draft` followed by a deeper `or Archived`. At the section boundary, an SSF declaration accidentally moved to column one must reach state recovery at all. Preserve separate handling for unknown headings and raw action/query indentation.

**4. Test observable damage as well as counts.** Run mutations through `spec::read`, count every error including two on one line, and check kind and physical position for unambiguous edits. The probe misses same-line doubles, and its “silent” count excludes warning-only readings. Classify mutations by the resulting text in context. `a unique Token` → `a uniqe Token` is a legal explicitly named field. Appending `!` to `Rule:` changes prose. For ambiguous edits, specify acceptable readings. For a uniquely recoverable move, assert field ownership and unaffected schema entries; the right error count can accompany the wrong tree.

Keep the proposed mutations and add deleting/inserting `with`, moving an entire block, outdenting to column one, breaking a wrapped list or its continuation indentation, explicit irregular singulars, and malformed classifications referenced through inherited stages. For two mistakes, compare the combined diagnostics with the union of the two isolated results, including kinds and locations. Include the **same spelling in different scopes** and the `label`/`text` case within one block. Disjoint vocabularies alone cannot expose excessive suppression.

**5. Implementation shape.** Keep physical widths and section ownership in `layout.rs`, role-specific parses and binding extraction from recognizable forms in `grammar.rs`, and tree construction in `state.rs`. A private `state/structure.rs` can own scoring and reconstruction. In `check/`, extend `names.rs` with typed keys and `Found`, `Failed(origin)`, or `Missing`; split lookup into a sibling module if needed. Existing checker passes should retain their SSF-specific diagnostics. I would budget roughly 100–300 net additional production lines over today’s 3,440 after deleting shift tracking, stray promotion, and rejected-word scans. That is a planning estimate; the acceptance criteria should be preserved owners, localized diagnostics, and independent mistakes still visible.

---

## GPT-6.2 Sol

---

Keep the three-part design. Use minimum-cost recovery to rank plausible readings, a scoped resolver to track which declarations failed, and mutation tests to check both diagnostics and recovered meaning. The proposal’s main risk is treating a cheap recovery as sufficient evidence for what the author meant.

## 1. Block structure

A line that parses in the other position should usually beat discarding it at its written depth. Consider this state body:

```text
  a set of Items with
    unique title
  a title Text
```

Discarding `a title Text` and indenting it each cost one. The written-depth tie-break discards the field, so a scoped resolver would also report `UnknownUniqueField`. Prefer the reading that retains the parsed field. Conversely, `a set of Items with` followed by an otherwise well-formed sibling declaration should still favor `EmptyWith` over moving the sibling into the block.

After correction count, prefer fewer discarded forms, then fewer changes to written depths and ownership, then less total movement. Use shift continuity only after those criteria. If `a set of Tags with` has `a Color` and `a Title` aligned beside it inside `Items`, indenting `Color` alone and indenting both cost one run. Moving both changes the owner of `Title` on weaker evidence. Count runs as candidate block edits where the lines move together structurally. Two adjacent independent outdents can leave identical text to one shifted block, so the reader cannot always distinguish them.

`a set of Items` followed by a deeper `a Title` is equally consistent with a missing `with` and an overindented singleton. Favor `MissingWith` as the deterministic convention. A final `a Title` outdented from a populated block can even be a valid singleton as written. Preserve valid readings in those cases.

Charge an odd indent or tab once, while keeping the amount and context of movement in the ranking. A failure should inherit the structural capabilities of whatever form the grammar recovered. For example, `a title Text !` still looks like a leaf. Letting it own a deeper `a Name` for free hides a separate indentation error. Conversely, retain a provisional body under a `seq` field written with `with`, report `SeqFieldBlock`, and check the body for independent errors.

Recognize wraps using the classification grammar and retain physical spans. A malformed wrap must stop before a separately recognizable field or `unique` line. Also address the section boundary explicitly. Today a state declaration pulled to column one leaves `state` before the solver sees it.

## 2. Name resolution

Centralize lookup, with keys that distinguish set names, member and classification types, `(set, qualifier)` pairs, and `(block, field)` pairs. Derive failed entries from recognizable declaration slots through the same naming rules used for successful declarations. For `a label Color !`, the failed field is `label`. Entering every word as a possible field hides an independent `unique color` in the same block. The current reader already hides it.

Normalize to NFC and allow narrowly defined repairs in the expected slot, such as `flags` → `Flags` for a malformed set declaration. Derive `Berry` from an explicit `(Berry)` and use the ordinary final-`s` rule where the grammar calls for it. Blanket case and suffix folding conflates unrelated field names and subset qualifiers. Exact successful bindings should win. Keep implicit value types as a caller policy, since an unbound single type word can be legal.

Failed entries need provenance and must propagate through declarations blocked by earlier failures. They also need to account for relationships. In an `Active Items` block, start with `a tag Text` and `a Status is Ready or Pending`. Give `Ready Items` a `unique tag` line. Adding `!` to the classification produces an extra `UnknownUniqueField` today. `Ready Items` still resolves exactly, but its inheritance link to `Active Items` is gone. Record that specific provisional link and use it when explaining the failed lookup. An unrelated `unique missing` should still report an error. Continue checking local facts in rejected blocks even when their contents cannot enter the checked schema.

## 3. Implementation

Keep the layout reader responsible for physical indentation and sections, and the grammar responsible for parsed forms and recoverable declaration slots. Have `state.rs` assemble the tree from `LineForms` and a private recovery module return chosen placements and explicit repairs. Try the strict tree first, then rank repairs in the affected region. A depth-based dynamic program works for adjacent depth transitions and run costs. Wrap choices and owner-sensitive scoring need additional state, so bound the search and keep semantic checking out of the scoring loop.

In `check/`, keep `names.rs` for declaration binding. Put typed lookup and failure provenance in `resolve.rs`, and compute scope relationships after stage binding. Keep `Concept` and `Schema` separate. Budget roughly 3,500–3,900 source lines versus 3,440 today, excluding tests, with two small modules replacing the scattered recovery branches and rejected-word lists.

## 4. Property tests

Use the proposed oracle for mutations with a guaranteed error and an unambiguous location. For ambiguous mutations, require at most one error and constrain any error to a plausible repair site. For unambiguous indentation or delimiter repairs, assert recovered ownership or schema equality too. The probe misses two errors on the mutated line, so count all `Severity::Error` diagnostics and compare their kinds and spans. Apply mutations to tokens. `optinal` can parse as a field name and produce a warning, and appending junk inside a comment or `Rule:` can be legal.

Include the proposed mutations plus missing and extra `with`, one-line and whole-block shifts, outdents to column one, broken classification continuations, explicit singular damage, and malformed fields used by `unique`. Keep the disjoint two-mistake test, and add interacting pairs with independently known causes, such as a failed field plus an unrelated unknown field in the same `unique` line, or a malformed opener plus a malformed child. Use small fixtures for those relationships alongside the eleven examples.

I ran the `spec` tests and reproduced the probe’s 40 cascades and four elsewhere-only reports from a scratch copy of `cd074cd`.
