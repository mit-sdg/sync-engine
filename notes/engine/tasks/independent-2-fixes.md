# Task: independent review round 2 fixes

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`, commit `b745fc7` or later). Three fresh reviewers read the
`spec` crate; their reviews are in
`notes/advisors/10-independent-review/2-responses.md`. Read `AGENTS.md` first,
then the reviews. Each item names who raised it.

Most items are recovery bugs: **one mistake must give one message, and must
not hide an independent mistake.** The general fix is the same everywhere:
after reporting, keep reading what can be read, and treat the words of what
could not be read as names that failed.

## Source: recovery

1. **Words of every unrecognized line suppress follow-on errors** (Opus 1,
   Astra 5, Fable design note). Today only top-level unrecognized lines add
   their words to `rejected`, and qualifiers and targets never consult it, so
   `a Status is Draft, Published` (missing `or`) inside a block gives four
   errors once `a Draft Item` and `a Draft Item is Published` appear.
   - Add the words of every unrecognized line, at any depth (including a
     failed wrapped classification's joined text, item 2), to `rejected`.
   - One rule for the list: **a word on it never gets an "unknown name"
     error, in any position** (member type, qualifier, containment subject
     and target, subset declaration base). Member types and set names that a
     kept set owns are still left off the list (that rule stays).
   - A field name in a `unique` line is suppressed when it matches a rejected
     word with its first letter lowercased (`a Title !`, then `unique title`).
2. **A failed wrapped classification gives one message per line** (Opus 2,
   Fable 2). When a line ending in ` is` or `,` has lines under it and the
   joined text still fails, report **one** `UnrecognizedLine` at the first
   line, keep it as `Unrecognized` with the joined text, and do not read the
   continuation lines as members.
3. **Lines indented under a line that takes no block are dropped unread**
   (Fable 1, Opus 5). Keep reporting `UnexpectedIndent` once (at the first
   such line), and then:
   - under a field or `unique` line inside a block: read the over-indented
     lines as members of the **enclosing** block, so their own mistakes are
     found and later references resolve;
   - under a `seq` field with `with` (`SeqFieldBlock`), under a top-level
     containment sentence, and under an unrecognized line: read them for
     syntax only, then drop them;
   - under a `Rule:` line: leave as today (what follows is prose).
4. **A repeated declaration's fields are unknown to `unique` lines**
   (Fable 3). The fields of later declarations in a repeated block are not
   checked, so add their names to the block's rejected field names.
5. **A set name in a containment subject hides two mistakes** (Opus 3). After
   `ContainmentSetName`, keep checking the qualifier and the target against
   the set found by its plural name; record nothing.
6. **A repeated `state` heading joins blocks across the heading** (Astra 3).
   `state` / `  a set of Items with` / `state` / `    a Title` puts `title` on
   `Items`. Build the state tree separately for each occurrence of a section
   and append the results; prose and raw sections join their occurrences'
   lines as today.
7. **False near-misses** (Fable 5). `KeywordLikeField` only for a written
   field name, not one derived from type words (`a set of Optionals` must not
   warn). In `hints::near_keyword`, apply the one-edit test only to words that
   start lowercase, and keep the wrong-case test (`a Seat wth` must not
   suggest `set` for `Seat`; `a width Width !` must not suggest `with` for
   `Width`).
8. **Two messages on one section line** (Fable 6). A near-miss heading
   (`states`) that recovers to a section already present gives only
   `UnknownSection`, not also `DuplicateSection`. A heading whose first word
   is a section keyword followed by more text (`purpose Lets users do
   things.`) is reported once and read as that section, so there is no
   `MissingSection`.

## Source: simpler

9. **`grammar.rs`** (Opus 6). Replace the loops of mutable locals in
   `declaration` and `field` with `child()` lookups, as `containment` does
   (about 15 lines).
10. **Section names** (Astra 7). Resolve a heading straight to a
    `SectionName` (exact or near), instead of keyword strings that are looked
    up again (about 10 lines).

## Tests

11. **Cascade tests** (Fable 7, Opus 8). One table asserting the exact located
    diagnostics for: a field indented under a field, then `unique` naming it
    (also in a subset); an over-indented classification, then `a Draft Note`;
    a repeated declaration's field named by a subset's `unique` line; a
    classification missing its `or` inside a block, then `a Draft Item` and
    `a Draft Item is Published`; a failed wrapped classification (one
    message); `a Title !` then `unique title` and `unique title and missing`
    (the independent `missing` is still reported). Put the single-message
    cases in `concepts/bad/` snapshots where they fit.
12. **`no_panic.rs`** (Opus 4, Fable 8). Split the mutation test into one
    `#[test]` per mutation kind, so they run in parallel. Put about 20 random
    lines into each generated state section instead of one read per line.
    Apply whole-line mutations only to the header and state lines. Delete the
    `assert!(reading.schema.is_some())` that cannot fail.
13. **Deletions and merges, no rule lost** (Fable 9, Astra 8, Opus 7). Delete
    `actions_are_kept_as_written_for_now`,
    `repeating_a_field_does_not_repeat_its_classification`,
    `a_header_needs_an_uppercase_concept_name`,
    `names_may_be_in_any_cased_script`, and
    `a_singleton_cannot_declare_a_singular` (each covered elsewhere; check
    before deleting). Merge the four passing type-resolution tests and the
    four unnamed-collection tests in `check_fields.rs` into tables; add
    `common` helpers `subset_member(set, qualifier)` and
    `stage(classification)`; merge the four `sections.rs` tests that each read
    `COMPLETE` for one facet. Fix the loop in
    `nothing_is_indented_under_a_field_without_a_block_or_a_rule`, whose
    `if let` is always true.

## Declined (do not do)

- `unique title and and` for a field derived from a type named `And` (Astra 1):
  not a plausible name.
- Reporting a type collision hidden behind a duplicate field (Astra 2): needs
  several unusual mistakes on the same name.
- Skipping `ImplicitSetSingular` for an explicit singular equal to the stem
  (`a set of Categories (Categorie)`, Astra 4): the warning is still right.
- Optimizing dependencies in the dev profile (Opus): no clear gain measured.
- Checking blocks of dropped declarations (Fable 4): stated in the design
  notes instead.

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
counts before and after (3,185 and 3,071 now); test run time before and
after; any judgment calls.
