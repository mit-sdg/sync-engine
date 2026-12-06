# Task: review round 3 fixes

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`, commit `bb1a545` or later). Three reviewers checked round 2's
fixes; their replies are in `notes/advisors/09-code-review/3-responses.md`.
All three confirmed the round-2 fixes and found the cascades below. Read
`AGENTS.md` first. This is a small task: keep the changes local.

## 1. Classifications on a duplicate field (`check/classifications.rs`)

Today a classification line is skipped when its (scope, field name) was
already collected. That misses two cases (all three reviewers):

- **A subset repeating its set's classification.** `a Status is Draft or
  Final` under `a set of Items with` and again under
  `a set of Flagged Items with` gives `DuplicateField` (from `fields.rs`, which
  counts the set's names as the subset's) **and** `SharedStageValue`. When the
  subset block comes first in the file, the two messages land on different
  lines.
- **Two different classifications with the same field name.**
  `a flag Status is Open or Closed`, then `a flag Visibility is Hidden or
  Visible` in the same block: the second is skipped entirely, so
  `a Hidden Note` elsewhere gets `UnknownSubsetMember` and `a Visibility` is
  silently read as a value type. One mistake, three effects.

Fix, so that the field pass's `DuplicateField` is the only message:

- Walk `names.blocks` in their order (sets first, then singletons and
  subsets), the same order `fields.rs` uses, and delete the sort by position.
  A classification type's value order then comes from the first line in that
  order.
- Record **every** field name per scope as you walk (not only
  classifications). A classification line whose field name is already taken,
  in its own scope or, for a subset, in its set's scope, is still collected
  (its type is registered if new, and its stages that don't clash are bound)
  but **quietly**: none of its own messages (repeated value, values differ,
  type collision, shared stage value) are reported. A simple way is to send
  them to a throwaway `Vec`.
- Sibling subsets keep separate field names, and a shared stage value between
  two differently named fields is still an error.

## 2. Lines before the first section (`layout.rs`)

- **Once per run** (Opus, Fable). With the `purpose` keyword forgotten, every
  indented line before the first section gets its own `LineOutsideSection`.
  Report the first one only, and skip the rest of the run until the next
  left-margin line, reusing the flag that skips an unknown section's body
  (rename it, for example `skipping`).
- **A misspelled first section with no header** (Opus). A file whose first
  line is `purpse` takes that line as the header, giving `MalformedHeader`
  plus the lines under it as outside any section. Take the first line as the
  header only when it is neither a section keyword nor one edit from one
  (`hints::near_section` finds nothing), so `purpse` is read as an unknown
  section with its near-miss recovery, and the file gets `MissingHeader`.

## Tests

One test per case above, named after the rule: the subset repeat in both
orders; two classifications sharing a field name, with references to the
second's stage and type resolving; sibling subsets with the same field name
still valid; a run of lines before the first section giving one message; a
header-less file starting with `purpse`. No test mentions
`LineOutsideSection` today; these add it.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No `unwrap`, `expect`, or `panic`
in library code. One mistake, one message. Use `~/.cargo/bin/cargo`. Do not
commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass with
no warnings; the eleven examples read and check with no diagnostics;
`.expected` files regenerated and any change reviewed.

## Report back

Files changed, test count, the line count of `crates/spec/src` before and
after (2,959 today), and any judgment calls.
