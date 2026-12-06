# Task: recovery step 3, the block structure

The lead designer approved a redesign of error recovery:
`notes/engine/03-recovery.md`. Read it first (all of it; this task builds
"Level 2: choosing the block structure", "At most one error per line", the
edit ranks of level 1, and the section boundary), then `AGENTS.md`. Step 2
(line repair) is done; step 4 (the name resolver) runs **at the same time in
another worktree** and owns `crates/spec/src/check/`: do not change files
there.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`).

## What to build

1. **Edit ranks** (`hints.rs` / `grammar.rs`). One-edit repairs are tried in
   rank order and only the first rank with any parsing edit counts: (1) a
   keyword's spelling or case, or a name's first-letter case; (2) inserting
   `or` / `and`; (3) removing one word. `a set of Notes wiht` must be
   repaired to `with` again, with the hint "Did you mean `with` instead of
   `wiht`?" (today the snapshots lost it).
2. **`layout.rs` keeps only the characters of indentation**: tabs, odd
   spaces, non-space whitespace, the first line, and sections. Remove the
   level and jump logic (shift tracking, `IndentationJump`). Each line
   carries its written depth (a best guess for tab and odd lines) and whether
   its indentation was already reported.
3. **The section boundary.** In the state section, a left-margin line that
   starts with `a`, `an`, `unique`, or `Rule:` is a state line pulled to
   column one, not a heading: it stays in the section at written depth 0.
4. **Line facts and fit** (`state.rs`). From each line's parse or repair:
   `top`, `member`, `opens`, `can_open`, `leaf`, and whether it is a
   collection opener (a set or seq declaration, a subset of one, a set field)
   or a singleton opener. Fit rules as in the design (including `unique`
   lines and the `unique` modifier only under a collection's block). An
   unrecognized line: `opens` if its text ends in ` with`, otherwise `leaf`;
   it fits anywhere and is never charged for its own failure. Wraps are
   recognized first, as today.
5. **The chosen depths** (`state/structure.rs`, a private module). An exact
   dynamic program over the state lines with the design's cost table and
   ranking (cost, then fewest moved lines, then smallest total move, then
   as written). Valid files take the zero-cost reading. Then build the tree
   and give **one message per correction**:
   - `IndentedTooFar` / `IndentedTooLittle` (new kinds, replacing
     `IndentationJump` and `UnexpectedIndent`) at the first line of each
     moved run, worded with the number of levels;
   - `EmptyWith`, `MissingWith`, and the misplaced form's unrecognized-line
     message, as today.
   Delete what this replaces in `state.rs`: `no_block`, stray promotion,
   `recover_members`/`stray`, and the jump rules. A `seq` field written with
   `with` keeps its block (checked for independent mistakes; its only message
   is `SeqFieldBlock`).
6. **At most one error per line** (`lib.rs`, after checking): keep each line's
   first error, in pipeline order, and drop warnings on lines that have an
   error.

## Tests

- **A brute-force check of the dynamic program**: on short random line
  sequences (forms and written depths), compare its choice with exhaustive
  search over all depth assignments, by cost and ranking.
- **The design's examples** as one table (written lines → chosen tree and
  messages): first field pulled out; a middle field pulled out with a `unique`
  line after it; `a set of Sessions with` pushed under a singleton; only a
  declaration pushed in; a whole block pushed in; `unique a and b` under the
  field before it; `a set of Notes` with fields under it (`MissingWith`);
  `a set of Tags with` followed by a declaration with its own block
  (`EmptyWith`); `a set of Tags with` followed by `a unique Name` at the same
  depth (moved in); a field pulled to column one inside a block.
- **The mistakes test** (`tests/mistakes.rs`): relax its oracle where it is
  stricter than the design: for clear-location mistakes, exactly one
  **message** on the mistaken line (an error, or a warning if there is no
  error, as for `a uniqe Name`, a valid field that gets `KeywordLikeField`),
  of any kind; for ambiguous mistakes, at most one error, on the mistaken
  line, its old or new owner, or the line it moved under. Then lower its
  baselines to the new numbers (today: single 121, pair 2, schema 69). Step 4
  will lower them further; if both change the same constant, the merge keeps
  the smaller.
- Update `.expected` snapshots for the new kinds and messages; review each
  change.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No threads. No `unwrap`, `expect`, or
`panic` in library code. Deterministic output. Message wording in `errors/`
(you may add the new kinds and their wording; do not change `check/`). Use
`~/.cargo/bin/cargo`. Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass with
no warnings; the eleven examples read and check with no diagnostics.

## Report back

Files changed; test count; `crates/spec/src` line count before and after
(about 3,620 now); the mistakes test's numbers per category and per mistake
kind; any judgment calls, especially in the ranking.
