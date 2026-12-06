# Advisor round: a design for error recovery in the `spec` crate

You are a design advisor. You may read files in the repository and run
read-only commands and the tests; scratch work only under
`/tmp/advisor-<your model name>/`. Do not edit, create, or delete files in the
repository, and do not commit.

Repository: `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon`, branch
`rust-engine`, commit given in the message that sent you here.

## Context

The `spec` crate reads `.concept` files (an indentation-based format; the
state section is written in SSF) into "what was written" and a checked
schema. Its code guidelines are in `AGENTS.md`. Guideline 7 says: errors are
values, nothing panics, and **one mistake gives one message** (an error caused
only by an earlier one is suppressed). The lead designer wants every plausible
case handled well, with a robust and elegant design, not a pile of patches.

Over several review rounds, recovery grew case by case. A probe now applies
one ordinary mistake to one state line of each of the eleven example concepts
(425 files): 40 still give extra messages, and fixing reviewers' cases one by
one did not change that number. The probe is at `/tmp/cascade-probe/src/main.rs`
(run with `~/.cargo/bin/cargo run -q --release` in that directory; it reads
the snapshot at `/tmp/spec-snapshot`).

## The proposal

Read `notes/engine/03-recovery.md`: three mechanisms (the block structure
with the fewest corrections, one name table with failed entries, the rule as
a property test). Then read the code it would replace: `crates/spec/src/layout.rs`,
`state.rs`, `check/names.rs`, `check/types.rs`, `check/fields.rs`,
`check/classifications.rs`, `check/containment.rs`.

## What to send back

1. **Is the design right?** Is "fewest corrections" the right principle for
   structure, and is the cost model (runs of moved lines, empty/missing
   `with`, misplaced line forms, free moves for lines already reported) and
   the tie-breaking correct? Give concrete inputs where it would choose
   wrongly, and the fix.
2. **The name table.** Is one resolver with failed entries and loose matching
   sound? Where could it hide an independent mistake, or still cascade?
3. **Simpler or more elegant alternatives** for either mechanism, if any.
4. **The property tests.** Is the oracle right ("at most one error; exactly
   one, on the mistaken line, for always-error kinds"; the two-mistake
   test)? Which kinds of mistake should the list include?
5. **Shape of the implementation:** modules, types, and the rough size
   compared with today's code (`crates/spec/src` is about 3,440 lines).

Be concrete. Keep it under about 1,200 words. Reply in your response.
