# Task: recovery step 1, the mistakes test

The lead designer approved a redesign of error recovery:
`notes/engine/03-recovery.md` (read it first, then `AGENTS.md`). This task
builds its oracle: a test that applies ordinary mistakes systematically and
checks "one mistake, one message" and "no hidden mistakes". Later steps will
make it pass; for now it records a **baseline** that may only go down.

Work in the worktree given in the message that sent you here, on its branch.
Only `crates/spec/tests/` (and `concepts/` fixtures if needed) change; do not
touch `crates/spec/src/`.

A scratch probe that does part of this already exists at
`/tmp/cascade-probe/src/main.rs`; read it, but the test must be better.

## The test: `crates/spec/tests/mistakes.rs`

### Inputs

- The state lines of the eleven `concepts/examples/*.concept` files.
- A few small fixtures (inline strings) for relationships the examples lack:
  a stage of a classification declared on a subset with a `unique` line naming
  an inherited field; a set field with a `with` block; a parameter's set.

### Mistakes, applied to tokens of one state line

Each kind is one function from a line (and its neighbors, for moves) to zero
or more mutated texts:

| Kind | Mutation |
| --- | --- |
| keyword typo | one keyword (`with`, `set`, `seq`, `of`, `is`, `or`, `and`, `unique`, `optional`) replaced by a one-letter typo |
| missing `with` | the final `with` removed from a line with lines under it |
| extra `with` | `with` added to a line with no lines under it |
| missing `or`/`and` | the conjunction of a list removed |
| junk | ` !` appended |
| lowercase type | the first type name's first letter lowercased |
| capital field | a written field name's first letter uppercased |
| too far | the line indented one level (two spaces) too far; also one space too far |
| too little | the line indented one level too little |
| tab | the line's first level written as a tab |
| block shift | a declaration and all its lines indented one level too far |
| column one | the line pulled to column one |
| broken wrap | a classification wrapped after `is` (in a fixture) with its continuation's conjunction removed |

Classify each mutated file **by what it produces in context**: if the mutated
file reads with no diagnostics at all, the mutation made another valid text
(for example `optinal` as a field name): skip it.

### Oracle

Count **every** `Severity::Error` (two on one line count as two), and check
kinds and positions:

1. **Clear location** (keyword typo, missing `or`/`and`, junk, lowercase type,
   capital field, tab, missing `with`): exactly one error, on the mutated
   line.
2. **Ambiguous** (too far, too little, extra `with`, block shift, column
   one): at most one error, on the mutated line or the line that owns it
   (its block's opener).
3. **No internal errors**, positions inside the file, diagnostics sorted
   (move these assertions here from `no_panic.rs`).

Schema equality for clear repairs (the recovered schema equals the original
example's) is the goal of later steps: compute it and report it, but only
count it in the baseline, do not fail on it yet.

### Two mistakes

From the clear-location mutations, build pairs (deterministically, a few
hundred at most):

- lines in different top-level declarations;
- lines in the same block;
- lines that share a word in different scopes.

Oracle: the pair's errors equal the union of each mistake's errors alone
(kinds and positions). Add the fixture pair `a label Text !` with an
unrelated `unique text` in the same block: both errors must appear.

### Baseline

The test prints every failure (file, line, kind, mutated text, the errors it
got) and fails only if the number of failures **in each category** is above a
constant baseline in the test file (single-mistake oracle, two-mistake
oracle, schema equality). Set the baselines to today's numbers. Later steps
lower them; the goal is zero.

### Speed and the old tests

The test must run in well under a second in a debug build. Delete the three
example-mutation tests in `no_panic.rs` that this test now covers; keep the
random-line and random-file tests.

## Rules of the road

Follow `AGENTS.md`. No threads. Use `~/.cargo/bin/cargo`. Do not commit,
push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass.

## Report back

The baseline numbers per category and per mistake kind, the test's run time,
and the ten most common failure shapes.
