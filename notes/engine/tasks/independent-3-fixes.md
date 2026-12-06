# Task: independent review round 3 fixes, and stage inheritance

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`, commit `da1e349` or later). Three fresh reviewers read the
`spec` crate; their reviews are in
`notes/advisors/10-independent-review/3-responses.md`. Read `AGENTS.md` first,
then the reviews. Each item names who raised it. The source grew by about 300
lines over the last two rounds; this round should **shrink** it apart from the
one new feature (item 1).

## 1. New: a stage inherits the fields of the subset it lies inside

Decided by the lead designer; see `notes/ssf/05-classifications.md`
("A stage inside a stage has the fields of both") and
`notes/engine/02-checking.md` (step 2, "Stages").

```text
a set of Grades with
  a Score
  a Stage is Draft, Released, or Excused
a set of Released Grades with
  a releasedOn Time
  a Timeliness is Late or Punctual
a set of Late Grades with
  a penalty Number
  unique releasedOn            -- accepted: releasedOn is a field of every late grade
```

- `SubsetKind::Stage` gains `within: Option<String>`: the qualifier of the
  subset whose block declared the classification (`Some("Released")` for
  `Late`), `None` when it is declared on the top-level set.
- A subset block inherits the fields of its set **and of every subset it lies
  inside**, following the chain. A field name repeated from any of them is
  `DuplicateField`; `unique` lines may name any of them. The classification
  pass's "name already taken" check uses the same chain.
- Check blocks after the blocks they inherit from (sets, then subsets in chain
  order). The chain cannot loop (a value that names its own subset is already
  `OwnSubsetAsStage`).
- Tests: the example above (accepted, and `unique releasedOn` recorded);
  `a releasedOn Time` repeated under `Late Grades` is `DuplicateField`; a
  classification on a plain subset (`Major Items` inside `Flagged Items`); a
  two-level chain; `within` in the schema. Replace the test that pinned the
  old behavior (only the top-level set's fields).

## 2. Recovery bugs

2a. **Lines under a `seq` field** (Astra 1, Opus 4, Fable 3). They are most
    likely meant as pair fields, so never promote them into the owner: with
    `with`, report only `SeqFieldBlock`; without `with`, report one
    `UnexpectedIndent`; in both cases read the lines for syntax only.
2b. **Lines under an unrecognized line** (Opus design note, Fable 3). The
    reader cannot know whether the broken line was meant to take a block
    (`a set of Notes wiht`), so report no `UnexpectedIndent` there; read the
    lines for syntax only, as today.
2c. **An indentation jump splits a block** (Astra 2). Read a line that jumps
    at one level below the previous line, like odd indentation, and read the
    lines after it relative to it: until a line comes back to the jumped
    line's written depth or less, reduce each line's depth by the same amount,
    with no further message. So `    a set of Notes with` / `    a Title` (the
    declaration has two extra spaces) keeps `title` on `Notes`, and a whole
    block shifted right gives one message and keeps its shape.
2d. **One extra space on a field gives two messages** (Fable 5). A line with
    odd indentation under a line that takes no block is already reported:
    no `UnexpectedIndent` for it.
2e. **A classification wrapped before `or`** (Fable 2).
    `a Status is Draft, Published` / `  or Archived` gives three messages. Any
    failed line with lines under it is joined with them and tried as a
    classification; if that parses, accept it (so a classification may wrap at
    any word). If it does not parse, keep today's rules.
2f. **A declaration-line typo leaves its member type unknown** (Opus 1).
    `a set of Notes wiht` puts `Notes` on the rejected list but not `Note`, so
    later `a Flagged Note` lines get errors. Also add each rejected word minus
    a final `s`; the existing rule already removes words a kept set owns.
2g. **Prose indentation is rejected** (Fable 4). Purpose and principle are not
    interpreted, so indentation messages (jump, odd, tab, non-standard space)
    are not given for lines in those sections.

## 3. Warning and hint bugs

3a. **`ValueTypeIsSetName` skips parameter sets** (Opus 2, Fable 1). With
    `[Item]`, `an items set of Items` silently makes the value type `Items`.
    Drop the `declared == Written` condition.
3b. **Irregular plurals of a parameter** (Opus 3). With `[Category]`:
    `a set of Categories with` silently declares a second, concept-owned set
    whose member is `Categorie`; and a field `a set of Categories` becomes
    the value type `Categorie`. Warn in both cases (reuse
    `ImplicitSetSingular` if its wording fits, else a new kind) and suggest
    `(Category)`. Exact endings only (`ies` from `y`, `es`), as the existing
    rule does.
3c. **`with` hint on a non-final word** (Fable 6). `a width number` must not
    suggest `with`; suggest `with` only for the last word of a line.

## 4. Simpler

4a. **`value_types` in the fields pass** (Opus 5). `warn_value_type` already
    visits each value type once; collect them there (sets, singletons, then
    subsets, as decided) and delete the second tree walk in `check/mod.rs`
    (about 20 lines).
4b. **`state.rs` recovery** (Opus 6, Astra 5, Fable 8). One recovery function
    with one result type instead of `Option<(String, Option<Field>)>`; one
    helper for lines under a line that takes no block (`stray`), replacing
    `recover_members` and `append_members` (about 20 lines).
4c. **Classification collection** (Fable 7). Walk `names.blocks` directly,
    one set of taken names per block; delete the tuple list and its sort, and
    the test that pins which of two conflicting lines in a repeated
    declaration is reported (about 8 lines).
4d. **Dead conditions** (Fable 9): the singleton check at `fields.rs:154`,
    the `Kind::Internal` checks in `state.rs`, and `~ end` in the grammar
    where `sp` or `EOI` must follow.

## 5. Tests

5a. **Rules with no failing case** (Fable 10), as rows in existing tables:
    `a Verified User` when `Verified` is a subset of another set; `unique
    name` after `unique name and email` is not a repeat; an unknown subject
    with a known target is not recorded; word boundaries for `set`, `seq`,
    `of`, `with`, `unique`, `optional` (`a settings Config`, `an offset
    Number`) and `_` in names; lines under a top-level `Rule:`; the pair-field
    warning with a subset-member element; a line indented by one no-break
    space.
5b. **Tables and deletions** (Opus 7, Fable 11, Astra 7). Merge the
    single-mistake tests that share a shape into one table per file (each row:
    lines, exact located diagnostics, and what is kept), including the seven
    containment tests and the three repeated-unique tests; fold the three
    parser checks Astra names; drop the duplicate state-line cases that
    `bad/state-lines.concept` already pins; delete
    `a_member_type_owned_by_a_later_set_does_not_count_as_rejected`,
    `subsets_with_the_same_written_words_can_have_different_parents`, and the
    second case of
    `a_rejected_set_does_not_hide_an_unknown_subset_of_a_kept_set`. Move
    `keyword_hints_allow_lowercase_typos_and_wrong_case` to `state_lines.rs`.
5c. **`no_panic.rs`** (Astra 3). Skip a mutation that has no eligible line
    (an example with an empty state must not divide by zero). Keep the three
    mutation tests separate and the case counts as they are.
5d. A failing case for every bug above.

## Declined (do not do)

- A line nested under a broken wrapped classification (Astra 4): two unusual
  mistakes at once.
- Threads in the tests or the reader (Astra 6): the lead designer wants
  parallelism in parsing only for a large measured gain.
- Folding the three mutation tests into one loop (Fable 12): they run in
  parallel as separate tests.
- A warning for `a set of Address` (Fable design note): left for later.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No `unwrap`, `expect`, or `panic` in
library code. Deterministic output. One mistake, one message. Message wording
in `errors/`. Use `~/.cargo/bin/cargo`. Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass with
no warnings; the eleven examples read and check with no diagnostics; every
`.expected` change reviewed.

## Report back

Files changed; test count; `crates/spec/src` and `crates/spec/tests` line
counts before and after (3,292 and 3,158 now); test run time; any judgment
calls.
