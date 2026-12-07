# Independent review: actions and queries in the `spec` crate

You are one of two independent reviewers. You have not seen any earlier
review, and that is on purpose: we want your own reading of the code.

## Ground rules

- **The repository is read-only for you.** Do not edit, create, or delete any
  file in it, and do not commit. Another agent is editing other crates (and
  `concepts/examples/Flagging.concept`, `Sessioning.concept`) right now; read
  those two with `git show HEAD:<path>`.
- **Do not run cargo in the repository.** To run things, export a clean copy
  and use its own target directory:
  `mkdir -p /tmp/review-<your model name> && git -C /home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon archive HEAD | tar -x -C /tmp/review-<your model name>`,
  then `~/.cargo/bin/cargo test -p spec` there (cargo is not on the PATH).
  Build only `spec`. A tiny scratch crate depending on that copy by path lets
  you run any input through `spec::read` and see the real diagnostics;
  please confirm bugs this way and say which ones you ran.
- **Delete `/tmp/review-<your model name>/` when you are done** (disk is
  short).

Repository: `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon`, branch
`rust-engine`. The work to review is commit `0245720` ("spec reads and checks
actions and queries"; `git show 0245720`).

## What the code is

The `spec` crate reads a `.concept` file (purpose, principle, state, actions,
queries) and turns it into a checked schema. Its state reading was reviewed
over nine earlier rounds and is out of scope, except where commit `0245720`
changed it. The new part reads and checks the **actions** and **queries**
sections:

- `written.rs`: positioned `Action`, `Query`, `Part`, `Refusal`, `QueryShape`.
- `core/concept.pest`, `core/grammar.rs`: signature lines, `refuses` lines,
  prose lines, the reserved `where`.
- `core/behavior.rs`: groups the lines of the two sections.
- `core/layout.rs`, `recover/line.rs`: changes for the new sections.
- `core/check/signatures.rs` (and `types.rs`, `fields.rs`): checking into
  `Schema::actions` and `Schema::queries`.
- `report/`: messages and kinds.
- Tests: `crates/spec/tests/check_signatures.rs`, the mutations in
  `tests/mistakes/`, and the snapshots `concepts/bad/actions.*` and
  `concepts/bad/queries.*`.

`crates/spec/src` is about 4,570 lines; the new code is about 500 of them.

## What the lead designer wants

1. **Code:** human-readable, very simple, minimal. The shortest code that
   stays clear. Fewer moving parts, fewer types, less bookkeeping.
2. **Tests:** fewer but stronger, and fast. Every rule tested once, by a test
   that would fail if the rule broke.

## Read first

1. `AGENTS.md`: the code guidelines.
2. `notes/spec/02-actions-and-queries.md`: the decided syntax and rules
   (the specification of this work). `notes/spec/01-concept-file.md` for the
   file and indentation rules; `notes/engine/03-recovery.md`, "Priority".
3. `notes/engine/tasks/spec-actions-queries.md`: the task as given.
4. The code and tests above.

## What to look for

1. **Bugs.** Behavior that differs from the decided rules; possible panics;
   nondeterministic output; input wrongly accepted or rejected (a type that
   should not resolve, a duplicate name not caught, a query with refusals, an
   action output with `many`); wrong positions; a mistake that gets no
   message. Give a concrete input for each.
2. **Less code.** Concrete changes that keep behavior and remove code or
   moving parts, especially where the new code repeats what the state reader
   or checker already does.
3. **Tests.** Redundant or weak tests, and rules with no failing-case test.
4. **Deletions.** Anything that can simply go.

**Error handling (decided).** Every mistake must get at least one message;
extra messages after a mistake are acceptable. Do not report cascades.

**The bar.** Report a bug of any size, if the mistake is one an author could
plausibly make. Report a simplification only if it saves about 10 lines or
more, or removes a type, module, or concept. Report a test change only if it
cuts test code or time without losing coverage, or adds a missing rule.

**Out of scope.** The design (the syntax, the rules, the message wording) is
decided; if you think part of it is wrong, say so in one short "Design note"
at the end. Code generation and the engine are out of scope.

## What to send back

A ranked list, most valuable first. For each item: **kind** (bug, simplify,
test, delete), **where** (file and lines), **problem** (one or two
sentences), **input** (for bugs; say if you ran it), **proposal**, **saves**,
**risk**.

End with **Verdict: HAPPY** (nothing above the bar remains) or **NOT HAPPY**.
Keep it under about 1,000 words. Reply in your response; do not write files
outside your scratch directory.
