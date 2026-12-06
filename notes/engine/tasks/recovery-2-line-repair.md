# Task: recovery step 2, repairing a line

The lead designer approved a redesign of error recovery:
`notes/engine/03-recovery.md` (read it first, then `AGENTS.md`). This task is
**level 1: repairing a line**. Later steps do the block structure and the
name resolver; do not start those.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`).

## What to build

A state line that does not parse (in its position: top level or inside a
block) is tried with **one small edit** to its words:

- a word replaced by a keyword it is one letter from or differs from only in
  case (`wiht` → `with`, `Set` → `set`); the keywords are those the grammar
  uses;
- the first letter of a word changed in case (`flags` → `Flags`,
  `Title` → `title`);
- one word removed (`a Reporter !` → `a Reporter`);
- `or` (in a classification's values) or `and` (in a `unique` line's fields)
  inserted before the last item of a list.

Parse every candidate in the same position. Then:

- **All parsing candidates mean the same thing** (equal after ignoring
  positions): use that reading **provisionally**. The line keeps exactly one
  error (`UnrecognizedLine`), whose hint names the edit (for example "Did you
  mean `with` instead of `wiht`?", "Remove `!`.", "Write `Flags` with a
  capital letter.", "Add `or` before the last value."), and the line is
  otherwise read as if written that way: its block, its names, everything.
- **No candidate parses, or the candidates disagree:** the line stays
  unrecognized, as today. Keep the parsing candidates' readings in what was
  written, so the name resolver (a later step) can derive failed bindings
  from them:

  ```rust
  pub struct Unrecognized {
      pub text: Text,
      /// Readings that one small edit would give, when they disagree.
      pub readings: Vec<Member>,   // or TopLevel, by position
  }
  ```

  Choose the simplest shape that works for both positions and say what you
  chose.

**Positions.** Names in a repaired reading point at their own words in the
original line: keep each word's original offset and map the parser's offsets
back (as wrapped classifications already do).

**Wrapped classifications.** Apply the same repairs to a wrap's joined text.

**One home for edits.** The one-edit search lives with the hints
(`hints.rs`), so the hints that today only suggest a fix become the fix that
is used. Remove the hint code this replaces. Hints that are not edits
(`Rule:` marker, modifier order, classification outside a set) stay.

**Speed.** Only failed lines are repaired; a line has a handful of words, so
a few hundred tiny parses at most per failed line.

## Tests

- One test per edit kind: the line reads as repaired (check the written
  value), with exactly one error whose hint names the edit, and a later line
  that depends on it (`Open Flags`, `unique reporter`) gives no error.
- Two edits that parse but disagree stay unrecognized, with both readings
  kept.
- Positions of names in a repaired line point at the original text.
- Update `.expected` snapshots whose hints change; review each change.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No threads. No `unwrap`, `expect`, or
`panic` in library code. One mistake, one message. Message wording in
`errors/`. Use `~/.cargo/bin/cargo`. Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass with
no warnings; the eleven examples read and check with no diagnostics.

## Report back

Files changed, the shape you chose for unrecognized readings, test count,
`crates/spec/src` line count before and after (3,436 now), and the probe's
numbers: run `~/.cargo/bin/cargo run -q --release` in `/tmp/cascade-probe`
after pointing its `Cargo.toml` dependency at
`/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec` (today: 40
cascades out of 425).
