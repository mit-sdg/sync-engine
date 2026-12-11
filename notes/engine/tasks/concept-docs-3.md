# Task: make the `concept` docs example-rich

The lead designer likes the rewrite in `crates/concept/` (README,
`docs/how-it-reads.md`, `docs/reference.md`) and asks for one more pass.

## What to change

**Examples carry the explanation.**
- Where an example shows something, keep the example and cut the sentences
  that describe the same thing.
- A reader should be able to skim the examples and understand most of the
  page.
- This applies to every section, not only the two below.

**"How is a file laid out?" ends with one complete example file.** It shows
everything the section talks about:
- the header with parameters, and all five sections in order;
- prose in purpose and principle;
- state with a set, fields one level under `with`, a classification, a
  subset or stage block, and a `unique` line;
- actions with a refusal and behavior prose, and queries;
- a comment, and `--` kept as text in prose.

Annotate it so a reader sees which part is which. Comments in the file or
short notes after it both work, but remember that `--` in prose is text.
Use the same Publishing concept as the README if it stretches to cover all
of this; otherwise write a new one. It must read clean through
`concept::read`.

**"How does the reader repair a line?" starts with why and what.**
- Why: a slip such as `wiht` would otherwise make the reader misread the
  lines after it and bury the real mistake under follow-on errors. Show that
  with a short example.
- What a repair is: one small edit to one line, reported as an error, and
  used so the rest of the file is checked as intended.
- Then each kind of edit, shown by example with the real diagnostic: a
  spelling fix, a missing keyword, an extra word, and the ambiguous case
  that is not repaired.
- A table of slip, repair, and message works well here.

Apply the same start, why and what before how, to every section where it's
missing.

## Rules

- **Writing:** follow `notes/writing-guide.md`, and run its two-pass
  checklist again.
- **Accuracy:** paste only real output from `concept::read`.
- **What you may change:** only `crates/concept/README.md` and
  `crates/concept/docs/`.
- **Don't commit or push.**
- **Checks:**
  - every relative link resolves;
  - `cargo test -p concept` passes;
  - `cargo doc -p concept --no-deps` builds.
- **Report:** the sections changed, and how many lines of prose the examples
  replaced.
- **Where:** work in the worktree
  `/mnt/dev-temporary/sync-engine/worktrees/concept-docs-3`, with
  `CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/concept-docs-3`;
  scratch under `/mnt/dev-temporary/sync-engine/scratch/concept-docs-3`.
