# Task: revise the `concept` docs after a cold read

A cold reader (a newcomer who read the docs top to bottom without the code)
logged 53 places in `crates/concept/` where it got lost:
[concept-docs-cold-read.md](concept-docs-cold-read.md). Fix them.

## What to do

- Address every finding, or say in your report why one needs no change.
- These matter most:
  1. **One example.** Use one Publishing file across the README and both
     pages, shown before anything refers to it, with line numbers that
     match. A variant gets its own name, and you show it where it's used.
     The indentation example's source appears in the text, not only in its
     picture.
  2. **Introduce before use.** Every term and type gets a sentence of
     explanation before it's relied on (`Reading`, written concept, schema,
     stage, declaration, classification, key, repair, singleton, and so on).
     The README must make sense to someone who has never seen a `.concept`
     file.
  3. **One name per thing.** Pick one word for the reader's line fixes and
     use it everywhere.
  4. **Tables and pictures are introduced:** a sentence before each says what
     it shows and why. A table that needs its rules explained comes after the
     rules.
  5. **Show output.** When the docs say to run something, show what it
     prints, for the broken version and for the fixed one.
  6. **Contradictions.** Check each against the current code and make the text
     true. The indentation rule changed today: a level is any number of
     spaces or one tab, and the diagnostic kinds changed with it. If a
     contradiction is a real code problem, report it instead of papering over
     it.
- **Pictures:** don't edit the pictures. If one needs a change (for example the
  `→` in `two-views.svg`), list it in your report.

## Rules

- **Writing:** follow `notes/writing-guide.md`, and run its two-pass checklist.
- **Examples carry the explanation:** start each section with why and what
  before how, and paste only real output from `concept::read`.
- **What you may change:** only `crates/concept/README.md` and
  `crates/concept/docs/*.md`.
- **Don't commit or push.**
- **Checks:**
  - every relative link resolves;
  - `cargo test -p concept` passes;
  - `cargo doc -p concept --no-deps` builds.
- **Where:** work in the worktree
  `/mnt/dev-temporary/sync-engine/worktrees/concept-docs-4`, with
  `CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/concept-docs-4`;
  scratch under `/mnt/dev-temporary/sync-engine/scratch/concept-docs-4`.
- **Report:** which findings you fixed, which you didn't and why, the picture
  changes needed, and any code problems you found.
