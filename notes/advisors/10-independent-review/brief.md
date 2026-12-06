# Independent review of the `spec` crate

You are one of three independent reviewers. You have not seen any earlier
review, and that is on purpose: we want your own reading of the code, not a
check of someone else's list.

## Ground rules

- **The repository is read-only for you.** Do not edit, create, or delete any
  file in it, and do not commit.
- **You may run things.** Read-only commands (`cat`, `rg`, `wc`, `git log`,
  `git show`) and the tests (`~/.cargo/bin/cargo test`; cargo is not on the
  PATH) are fine.
- **Scratch work goes under `/tmp/review-<your model name>/` only.** For
  example, a tiny cargo project that depends on the crate by path
  (`spec = { path = "/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec" }`)
  so you can run an input through `spec::read` and see the real diagnostics.
  Please confirm bugs this way when you can, and say which ones you ran.

Repository: `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon`, branch
`rust-engine`. The commit to review is given in the message that sent you
here.

## What the code is

The `spec` crate is the first part of a new Rust engine for concept design. It
reads a `.concept` file (purpose, principle, state, actions, queries) and turns
its state section, written in SSF (Simple State Form), into a checked schema.
It is organized in three parts, so that reading valid SSF can be understood
on its own:

```text
crates/spec/src/core/     reads valid SSF: layout, grammar, wraps, blocks, checking;
                          emits raw problems (with `needs` and `declares`)
crates/spec/src/recover/  runs only on failures: one-edit line repair, the block
                          structure with the fewest corrections, failed names
crates/spec/src/report/   raw problems -> diagnostics: which to show, and all wording
written.rs, schema.rs     the public data; lib.rs `spec::read`
```

How recovery is meant to work is in `notes/engine/03-recovery.md`. The rule
"one mistake, one message" is tested by `crates/spec/tests/mistakes.rs`, which
applies thirteen kinds of ordinary mistakes to every state line of the
examples and checks one message per mistake, pairs of mistakes, and the
recovered schema; it keeps a baseline of known failures (29 single, 0 pair,
16 schema) that may only go down.

Today: `crates/spec/src` is about 4,860 lines. `crates/spec/tests` has about
130 tests plus the `concepts/bad/` snapshots; a test run takes about a second.
The mistakes test's known failures are 20 single, 0 pair, 3 schema. The
indentation rule is two or four spaces per level, the same throughout a file
(decided). `crates/codegen` and `crates/engine` are out of scope for this
round: they are being rewritten.

## What the lead designer wants

1. **Code:** human-readable, very simple, minimal. The shortest code that
   stays clear. Not clever, not dense. Fewer moving parts, fewer types, less
   bookkeeping.
2. **Tests:** **fewer but stronger, and fast.** Every rule tested once, by a
   test that would fail if the rule broke; no two tests checking the same
   thing; table-driven where many cases share a shape; quick to build and run.

## Read first

1. `AGENTS.md`: the code guidelines.
2. `notes/engine/01-parsing.md` and `notes/engine/02-checking.md`: what the
   reader and the checker must do. `notes/ssf/` defines what each SSF form
   means, if you need it.
3. The code in `crates/spec/src/`, the tests in `crates/spec/tests/`, and the
   test files in `concepts/` (`examples/` must read cleanly; `bad/` files have
   `.expected` message snapshots).

## What to look for

1. **Bugs.** Behavior that differs from the design notes or `notes/ssf/`;
   possible panics; nondeterministic output; one mistake giving two messages;
   an independent mistake hidden by another; input wrongly accepted or
   rejected; wrong positions. Give a concrete input for each.
2. **Less code.** Concrete changes that keep behavior and remove code or
   moving parts: needless types, indirection, bookkeeping, duplicated logic,
   helpers used once, modules that should merge or split.
3. **Tests.** Which tests are redundant, weak (would still pass if the rule
   broke), or slow; which could be merged into tables; whether the 13 test
   binaries should be one; how to make `no_panic.rs` faster without losing
   what it finds; and which important rule has **no** failing-case test.
4. **Deletions.** Anything that can simply go.

**Error handling (decided by the lead designer, 2026-12-06).** Every mistake
must get at least one message, but extra messages after a mistake are
acceptable and below the bar. Do not report cascades. Simplifications that
remove recovery code at the cost of a few extra messages are welcome.

**Recovery bugs as mistake kinds.** If you find a recovery bug, say which
kind of mistake (one line each, in the style of `tests/mistakes.rs`) would
catch it and all its instances, rather than only the single input.

**The bar.** Report a bug of any size, with one limit for recovery bugs
(one mistake giving several messages, or hiding another): each mistake
involved must be one an author could plausibly make on its own. Combinations
of unusual mistakes on the same names, and implausible names (a type named
`And`), are below the bar. Report a simplification only if it
saves about 10 lines or more, or removes a type, module, or concept. Report a
test change only if it cuts test code or run time without losing a rule's
coverage, or adds a missing rule.

**Out of scope.** The design itself (what SSF means, the format, the message
wording, the recovery policy in `02-checking.md`, the order of lists in the
schema) is decided. If you think part of the design is wrong, say so in one
short "Design note" at the end; it does not count against your verdict. Two recent
decisions are part of the design: `--` comments only where text is parsed
(not in prose or `Rule:` text), and a stage inherits the fields of the subset
its classification is declared on (`notes/ssf/05-classifications.md`). Do not
propose threads in the reader or the tests: the lead designer wants
parallelism in parsing only for a large measured gain.

**Considered and declined** (raise again only with a new argument):
- `Count::Many(Collection)` in `written.rs`;
- suppressing the second error when a subset declaration with an unknown set
  (`a set of Verified Usrs`) is later referenced as `a Verified User`;
- merging `errors/` into fewer files (the wording is kept in one place on
  purpose);
- one test binary instead of 13: measured, `cargo test --no-run` after
  touching `src/lib.rs` took 0.91–1.04 s with 13 binaries and 1.01–1.12 s with
  one;
- a depth limit against stack exhaustion from very deep nesting: a chain deep
  enough to matter needs a file of many megabytes;
- skipping `ImplicitSetSingular` for an explicit singular equal to the stem
  (`a set of Categories (Categorie)`): the warning is still right;
- optimizing dependencies in the dev profile: no clear gain measured;
- checking the blocks of dropped declarations: the design notes say they are
  not checked;
- folding the three example-mutation tests into one (they run in parallel
  as separate tests);
- a warning for a singular written as a set name (`a set of Address`): left
  for later;
- design questions already noted for the lead designer: one-value
  classifications (`a Status is Draft`), containment between two stages of one
  classification, and the extra errors after a missing singular on an
  irregular plural (`a set of People`, then `a Featured Person`).

## What to send back

A ranked list, most valuable first. For each item: **kind** (bug, simplify,
test, delete), **where** (file and lines), **problem** (one or two sentences),
**input** (for bugs; say if you ran it), **proposal** (a short sketch where it
helps), **saves** (lines or test time), **risk**.

End with:

- **Verdict: HAPPY** (nothing above the bar remains) or **NOT HAPPY** (the
  items above must be done first).
- Your estimate of how small `src` and `tests` could be while staying just as
  clear and just as well tested.

Keep it under about 1,200 words. Reply in your response; do not write files
outside your scratch directory.
