# Task: independent review round 1 fixes

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`, commit `3b9c971` or later). Three fresh reviewers read the
`spec` crate; their reviews are in
`notes/advisors/10-independent-review/1-responses.md`. Read `AGENTS.md` first,
then the reviews. Each item below names who raised it.

Two goals: fix the bugs, and make the tests **fewer, stronger, and faster**.
Do the source changes first, then the test restructuring.

## Source: bugs

1. **A line that fails to parse hides its block** (Fable 1). Today the lines
   under an unrecognized line are never read, and its names cause follow-on
   errors (`with` misspelled as `wiht` on `a set of Flags` gives two extra
   `UnknownSubsetSet`; `a title text` then `unique title` gives an extra
   `UnknownUniqueField`). Fix:
   - keep the line in "what was written" as `TopLevel::Unrecognized(Text)` /
     `Member::Unrecognized(Text)`;
   - still read the lines under it as member lines, so their own syntax errors
     are reported (their content is then dropped);
   - the checker puts every word of an unrecognized line on the `rejected`
     list, and `unique` lines consult that list for field names too.
2. **A subset as a stage of its own classification** (Opus 1, Fable 7).
   `a set of Published Items with` / `a Visibility is Published or Hidden` is
   accepted and makes `Published` a stage decided by a field only its own
   members have. Report a new error, `OwnSubsetAsStage`, at the value.
3. **A repeated section is never read** (all three). Append a repeated
   section's lines to the first section of that name (still reporting
   `DuplicateSection`), so mistakes in it are found and its lines are kept.
4. **One moved section gives two messages** (Fable 3). Compare each section
   with the one just before it, so `state, purpose, principle, actions` gives
   one `SectionOutOfOrder`.
5. **A stray indented line after the header gives two messages** (Fable 4).
   For a line outside any section, report only `LineOutsideSection`, not its
   indentation.
6. **An empty `Rule:` is accepted** (Fable 5). Require text after `Rule:`; give
   a hint that says to write the rule.
7. **Classifications under a duplicate set field are still reported**
   (Fable 6). Collect a duplicate field's nested block quietly, like a
   duplicate classification.
8. **Field names that are keywords cannot be named in `unique`** (Astra 4,
   Fable 7). `a Set` gives the field `set`, but `unique set and title` is an
   unrecognized line. In a `unique` line, a field reference is any lowercase
   name except `and`.
9. **The pair-field warning is missing** (Astra 2). `notes/ssf/10-set-field-fields.md`
   calls for a warning when a field inside a set field's block has the same
   name as a field of the element's own set (`an Amount` on Ingredients, and
   `an Amount` inside Recipes' `a set of Ingredients with`). Add warning
   `PairFieldShadowsElementField` at the pair field; both fields are kept. The
   element's set may be declared after the set field.
10. **A value type named like a declared set** (Fable design note).
    `a pinned set of Notes` (a named collection takes its words as the element
    type) silently becomes the value type `Notes`. When a value type equals a
    declared set's plural name, warn (`ValueTypeIsSetName`) and suggest the
    member type (`a pinned set of Note`).
11. **Raw actions and queries lose their line** (Astra 3). `Text.at` for
    actions and queries is the position of their first non-blank line, not the
    heading (keep the heading's position when the section is empty).
12. **Rejected names hide an independent error** (Astra 5). Filter the whole
    `rejected` list (names as well as singulars) against kept member types and
    set names after the sets are bound.
13. **Containment with two bad names reports one** (Astra 6). When the set is
    known, check the subject qualifier and the target independently.
14. **A repeated subset or singleton hides its own singular error** (Opus 7).
    Check the explicit singular before the duplicate check.
15. **Names accept fractions** (Astra 8). Names take letters, decimal digits,
    and `_`: use `DECIMAL_NUMBER` instead of `NUMBER` (marks stay allowed).
16. **A wrapped classification at the top level** (Fable 7) gets the generic
    hint; give it the "put it inside a set" hint.

## Source: simpler

17. **Repeated declarations once** (Opus 3, Fable 13). `Block` holds
    `declarations: Vec<&Declaration>`; when `bind_*` returns an existing scope,
    `names::collect` appends to that block instead of making a new one. The
    fields pass and the stage check use `declarations[0]`; the classification
    pass walks all of them with one set of taken names. Delete the `collected`
    map, the `declared` and `scopes` sets, and `Hash` on `Scope`.
18. **Drop `sets_without_singular`** (Opus 4, Fable 12): a set got its member
    by dropping `s` when `set.name.strip_suffix('s') == Some(&set.member)`.
19. **Prose paragraphs** (Astra 11): split the lines at blank lines, join each
    paragraph's lines with spaces, join paragraphs with `\n\n`.
20. **Small:** `Schema` derives `Default` (Opus); delete the misleading
    comment on `nodes_at(…, 0)` and the redundant `~ end` in `article`
    (Fable 14).

## Tests: fewer, stronger, faster

21. **Message snapshots for single-kind cases** (Fable 11). Every `Kind` gets
    at least one line in a `concepts/bad/*.concept` file, so its position,
    wording, order, and the absence of extra messages are all pinned by the
    `.expected` snapshot. One mistake per line, and no line's mistake may
    cause another message. Then delete the Rust tests that only assert
    `[Kind::X]` for a case the snapshots now cover. Organize the bad files by
    topic (layout, sections, state lines, names, subsets, classifications,
    fields, uniques, containment, warnings). Keep Rust tests for what a
    snapshot cannot show: the recovered schema, "what was written", and
    positions inside joined lines.
22. **Exact diagnostics in Rust tests** (Opus 5). Add
    `common::located(&Reading) -> Vec<String>` rendering each diagnostic as
    `"15:12 UniqueCollection"`, and assert whole lists with `assert_eq!`
    wherever a test checks diagnostics, so an extra message fails the test.
23. **Tables** (Opus 6, 9; Astra 10). One table for the repeated-declaration
    rule over set, singleton, and subset; one exact-equality table for the
    layout indentation cases (tab, other whitespace, odd, jump), asserting
    `Declared::Written` where a declaration must survive. Delete
    `check_names.rs` lines 191–196 (covered in `sections.rs`).
24. **Missing failing cases** (Fable 8, Opus 10, Astra 10): values that
    differ in the superset direction (`Draft or Published`, then
    `Draft, Published, or Archived`); odd-indentation recovery depth; tab
    recovery depth; the four-letter minimum for keyword hints; keyword word
    boundaries (`an android Device`, `an order Number`, `an island Name` read
    cleanly); continuation-line positions in a snapshot; a nested collection
    (`a tags set of set of String`) is rejected; and a test for each bug above.
25. **`no_panic.rs` faster and stronger** (all three). Run each distinct input
    once (Astra measured 4,224 reads of 2,668 distinct inputs); mutate words
    only on state lines; about 16 cases per mutation, 300 random state lines,
    50 random files; keep the seeds. Besides "no `Kind::Internal`", assert
    that every position is inside the file and diagnostics are sorted. Target:
    the whole test run under about 0.5 s.
26. **One test binary?** (Fable 10 measured 3.6 s → 1.0 s for
    `cargo test --no-run` after touching `src/lib.rs`; Opus measured no gain.)
    Measure both layouts yourself (three runs each, after `touch
    crates/spec/src/lib.rs`), adopt one binary only if it is clearly faster,
    and report the numbers. If you adopt it, update the `UPDATE_EXPECTED`
    command in `AGENTS.md`.

## Out of scope

- Whether a stage of a classification declared on a subset inherits that
  subset's fields (waiting for the lead designer).
- Deep-nesting stack limits (Astra 1, Fable 7): a chain deep enough to matter
  needs a file of many megabytes; declined.
- The design notes in the reviews other than item 10.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. Modules under about 300 lines. No
`unwrap`, `expect`, or `panic` in library code. Deterministic output. One
mistake, one message. Message wording in `errors/`. Use `~/.cargo/bin/cargo`.
Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass with
no warnings; the eleven examples read and check with no diagnostics; every
`.expected` change reviewed.

## Report back

Files changed; test count; `crates/spec/src` and `crates/spec/tests` line
counts before and after (about 2,997 and 3,110 now); test run time before and
after; the one-binary measurements; any judgment calls.
