# Task: four SSF rules decided in review

Do this after recovery step 5 (the `core` / `recover` / `report`
organization) is merged. Read `AGENTS.md` and `notes/engine/02-checking.md`
(the four rules are written there, marked "decided 2026-12-06"), and
`notes/engine/03-recovery.md` for how problems, `needs`, and `declares` work.

1. **Warning: a classification with one value** (`a Status is Draft`): every
   member is in that one stage.
2. **Warning: containment between two stages of one classification**
   (`an Open Note is Closed`): the subject is always empty.
3. **Warning: a set name that looks singular**: a name ending in `ss` with no
   explicit singular (`a set of Address` → member `Addres`); suggest
   `a set of Addresses (Address)`. Exact ending only.
4. **A missing singular on an irregular plural** (`a set of People`): keep the
   set with an unknown member type; one `MissingSetSingular` error; its block
   is still checked; lookups that need a member type and find none are
   explained by that declaration (its problem `declares` a wildcard member
   type), so they give no message; value-type positions are unaffected. The
   hint names the author's own word when the file uses exactly one undeclared
   member-type word: "`Person` is used below as a member type: write
   `a set of People (Person)`."

Tests: one snapshot line per new warning in `concepts/bad/warnings.concept`;
for rule 4, a table asserting the exact located diagnostics for
`a set of People` followed by `an optional Featured Person`,
`a Verified Person` field, and `a Featured Person is Big`, with and without a
second undeclared member-type word (the hint changes); and a block of
`People` with an independent bad field that is still reported. Add the
mistake kinds to `tests/mistakes.rs` if they fit. Keep the mistakes-test
baselines unchanged or lower.

Follow `AGENTS.md`. Wording in the report's messages. Use
`~/.cargo/bin/cargo`. Do not commit, push, or edit `notes/`. Done means
`cargo test`, `clippy --all-targets`, and `fmt --check` pass.

5. **Record which field defines a set's stages** (from the code generation
   review). Two fields in one block can share a classification type
   (`a workflow Status is Draft or Published` and `a previous Status`); only
   the `is` line defines stages. Add it to the schema (for example the field
   name in `SubsetKind::Stage`), and test it.
