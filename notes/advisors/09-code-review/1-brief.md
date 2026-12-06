# Code review, round 1: the `spec` crate

This is a new task in the same conversation. Unlike earlier briefs, **you may
read files in the repository** for this one. You must not edit, create, or
delete any files, and must not commit. Read-only commands (such as `cat`,
`rg`, `wc`, `git log`) are fine; running the tests is optional.

Repository: `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon`, branch
`rust-engine`, commit `deb0d5e`.

## What the code is

The `spec` crate is the first part of a new Rust engine for concept design. It
reads a `.concept` file and turns it into a checked schema:

```text
lines.rs → sections.rs → grammar.rs (+ concept.pest) → state.rs   "what was written"
check/ (names, classifications, subsets, fields, rules, warnings)  "the schema"
errors/ (every message), hints.rs (near-miss suggestions)
```

Size: about 3,270 lines in `crates/spec/src` and 2,060 lines of tests in
`crates/spec/tests`. The crate was written partly by me and partly by
implementation agents working from a design.

## What the lead designer wants

Code that is **human-readable, very simple, and minimal**: the shortest code
that stays clear. Not clever, not dense. Fewer moving parts, fewer types,
less bookkeeping.

## Read first

1. `AGENTS.md`: the code guidelines.
2. `notes/engine/02-checking.md`: the checker's design (what it should do).
3. `notes/engine/01-parsing.md`: how parsing is meant to work.
4. Then the code in `crates/spec/src/`, the tests in `crates/spec/tests/`, and
   the test files in `concepts/`.
5. `notes/ssf/` defines what each SSF form means, if you need it.

## What to look for

1. **Bugs.** Behavior that differs from the design or from `notes/ssf/`,
   possible panics, nondeterministic output, cascading errors (one mistake
   giving two messages), or inputs that are wrongly accepted or rejected. Give
   a concrete input that shows each bug.
2. **Simpler and shorter code.** Concrete changes that keep behavior the same
   but remove code or moving parts: needless types or indirection, bookkeeping
   that could be avoided (for example the tracking of rejected names to
   suppress follow-on errors), duplicated logic, borrowed lifetimes that owned
   data would remove, modules that could be merged or split more naturally,
   helpers that exist once.
3. **Structural simplifications.** Is the shape right? For example: could the
   checker be fewer passes; could "what was written" and the grammar walk be
   simpler; could the layout reader and sections be one module; is every
   public type needed?
4. **Tests.** Duplicated helpers, tests that test the same thing twice, tests
   that are hard to read, or missing tests for important rules.
5. **Deletions.** Anything that can simply be removed.

## What to send back

A ranked list (most valuable first). For each item:

- **kind:** bug, simplify, structure, test, or delete;
- **where:** file and line numbers;
- **problem:** one or two sentences;
- **proposal:** what to change, with a short sketch where it helps;
- **lines saved:** a rough estimate (for simplifications);
- **risk:** what could break.

End with your **top five** in one line each, and your estimate of how small
the crate could be while staying just as clear.

Keep it under about 1,500 words. Reply in your response; do not write files.
