# Task: documentation for one crate

Each crate gets documentation like `crates/concept/`: read its `README.md`
and `docs/` first, as the model. The lead designer reviewed that crate's docs
over several rounds. This brief carries what those rounds taught.

## What to write

All of it lives in your crate's directory.

1. **`README.md`, rewritten.** This is the front door:
   - what the crate is, in plain words, for a developer who has never seen
     this repository;
   - one running example, shown in full before anything refers to it;
   - what the crate gives you, explained through that example;
   - a runnable example, with its real output (for a broken input and a fixed
     one where the crate reports mistakes);
   - how it fits with neighboring crates;
   - where to read further;
   - the development commands.
2. **`docs/how-it-works.md`** (pick a better name if one fits, such as
   `how-it-reads.md` or `how-it-runs.md`). It's ordered by the questions a
   reader has, not by the code's modules. Each section starts with why and
   what before how. A last section is for people changing the crate: the
   module map and the internals.
3. **`docs/reference.md`,** if the crate has a public API worth more than
   rustdoc: how the types fit together and what is set when.

**Scale to the crate.** A small crate (`source`, `app`, `codegen-tests`) gets
a short README and maybe one page. A large one (`engine`, `composition`,
`codegen`, `persistence`, `transport-http`) gets the full set.

**Existing extra files:**
- `crates/persistence/FORMAT.md` is the journal format specification; keep
  it as the format reference, and edit it only for accuracy and the writing
  guide.
- `example-apps/tasks/README.md` documents the engine's example app; keep its
  run and test instructions.

## How it should read

- **Follow `notes/writing-guide.md`; it's binding.**
  - Use standard mode for the README and explanations, strict mode for
    references.
  - Run its two-pass checklist (the cut test and the survivor audit) on every
    paragraph before you finish.
- **Examples carry the explanation.** Where an example shows something, keep
  it and cut the sentences that say the same thing. Use one example across
  the README and the pages; give a variant its own name and show it where
  it's used.
- **Introduce before use.** Every term and type gets a sentence of
  explanation before anything relies on it. A newcomer must be able to read
  the README top to bottom without getting lost.
- **Introduce tables and pictures.** A sentence before each one says what it
  shows and why. A table that depends on rules comes after the rules.
- **Show output.** When the docs say to run something, show what it prints.
- **One name per thing,** with SSF's words where they apply (set, seq, field,
  subset, classification, stage, singleton, parameter, refusal).
- **Current state only,** in the present tense: no history, no plans, no
  "used to".

## Pictures

Another agent makes the pictures after you finish. Where a picture would
show something better than text (a structure, a mapping, a before and
after, a flow of data), leave an HTML comment there:
`<!-- picture: what it should show -->`. Don't create image files.

## Accuracy

- **Check every claim against the current code.**
- **Paste only real output,** from running the code: tests, scratch programs,
  or the crate's binaries.
- **If code and docs disagree,** make the docs true and report the mismatch.
  Don't change code.

## Rules and done means

- **Where:** work in the shared worktree
  `/mnt/dev-temporary/sync-engine/worktrees/docs-all`.
  - **Build directory:** `CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/docs-all`,
    shared with the other documentation agents (Cargo locks it, so wait if a
    build blocks).
  - **Scratch:** under `/mnt/dev-temporary/sync-engine/scratch/docs-all/<crate>`.
- **What you may change:** only your crate's `README.md`, its `docs/`, and for
  persistence `FORMAT.md`. Other agents are editing the other crates in the
  same worktree, so don't touch anything else.
- **Git:** don't commit or push, and don't run git commands that change the
  index or the working tree.
- **Checks:**
  - every relative link you wrote resolves;
  - `cargo test -p <crate>` passes;
  - `cargo doc -p <crate> --no-deps` builds.
- **Report:**
  - the files written;
  - the picture spots;
  - code and doc mismatches you found;
  - what the two-pass checklist made you change.
