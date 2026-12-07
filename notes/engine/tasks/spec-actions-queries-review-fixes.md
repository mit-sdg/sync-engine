# Task: review fixes for actions and queries in `spec`

Reviews: `notes/advisors/17-actions-queries-review/1-responses.md` (Opus 5.5
and GPT-6.2 Astra, both NOT HAPPY). Read `AGENTS.md`,
`notes/spec/02-actions-and-queries.md`, `notes/spec/01-concept-file.md`
(the comments rule), `notes/engine/03-recovery.md` ("Priority"), then the
reviews. Each item below names the review item it comes from; the reviews
have the inputs.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/spec` and `concepts/bad/`; other crates only
if they stop compiling because `written.rs` changed.

## Bugs

1. **`many(` and `optional(` with no space** (Opus 1): accept them, as
   `name(` is accepted (`(optional | many) ~ sp?`). Following a hint must
   never change a query's shape.
2. **An over-indented signature becomes prose** (Opus 2): a line under a
   signature that reads fully as a signature is not prose; it is reported
   (`IndentedTooFar`). Prose that only starts like a signature
   (`Note (for reviewers): …`) stays prose. Update the `sections.rs` test
   that relies on the old behavior.
3. **A misspelled or capitalized `refuses`** (Opus 3): when the first word is
   `refuses` ignoring case, or one edit from it, and the line reads as a
   refusal once that word is corrected, report it with a "did you mean
   `refuses`" hint. `Refused items are archived.` stays prose.
4. **`--` in behavior prose and `when` text** (Opus 4): both are prose, so
   `--` is ordinary text there, as in `Rule:` lines (the decided comments
   rule). Signature lines and the code part of a `refuses` line are parsed
   text, where `--` starts a comment. Update the test that asserts the old
   stripping.
5. **A malformed header hides signature mistakes** (Astra 1): check the
   actions and queries (and anything else that does not need the header)
   even when the header cannot be read; the public `concept` and `schema`
   stay as they are today for an unreadable header. Extra messages caused by
   the missing header are acceptable.
6. **Discarded signatures register value types and use up warnings** (Astra
   2): only parts that are kept, of signatures that are kept, add value types
   and get first-use warnings. Keep inputs before outputs.

## Less code

7. **One written signature type** (Opus 5, Astra 4): what was written is the
   same form for actions and queries, so `written.rs` has one `Signature`
   (name, inputs, outputs with the written shape, refusals, prose), built
   when its block ends, with no intermediate `Entry` vectors. The checker
   owns the shape rules (action output shape, empty action outputs, refusals
   in a query, a query without outputs) in its existing action and query
   match. Drop the `Option` on `queries` if an absent section is already
   reported and nothing else needs the distinction; otherwise keep it and say
   why.

## Tests

8. One line each in the `concepts/bad/` snapshots for bugs 1–3 and 6, and
   for the untested rules: a signature value-type warning (`remove (Items)`,
   Opus 6), an action `: many (…)` output, and an unnamed `seq of Item`
   (Astra 3). Assert a query's inputs in the existing shape test (Astra 3).
9. Run the width-independent signature mutations once, as the state
   mutations do; keep indentation mutations at both widths (Astra 5).

## Rules of the road

Follow `AGENTS.md` (few, short comments). No new dependencies. No `unwrap`,
`expect`, or `panic` in library code. Use `~/.cargo/bin/cargo`. Do not commit,
push, or edit `notes/`. Scratch under `/tmp/`, deleted when done.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D warnings`,
and `fmt --check` pass with no warnings; the eleven examples read with no
diagnostics; snapshots regenerated and the diff reviewed.

## Report back

Line counts of `crates/spec/src` and `crates/spec/tests` before (about 4,571
and the current tests) and after; the new `written::Signature`; the snapshot
diff; test time before and after; judgment calls.
