# Task: recovery step 4b, make steps 3 and 4 agree

Steps 3 (block structure) and 4 (name resolver) of the recovery redesign
(`notes/engine/03-recovery.md`) were built in parallel and merged in commit
`209e070` on `rust-engine`. Read the design, then `AGENTS.md`. Three tests
written in step 3 now fail, and one mistakes-test case regressed, because the
two steps assumed different rules for names on lines that could not be read.
This task settles the rule and makes code and tests agree. It is small: do
not reorganize modules (that is step 5).

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`).

## The rule (decided)

For a state line that does not parse:

1. **One-edit repairs agree** → the repaired reading is used provisionally;
   it declares names like any valid line.
2. **One-edit repairs disagree** → each reading's declarations are entered as
   failed bindings (with the same naming rules as valid declarations).
3. **No one-edit repair parses** → the line declares **nothing**, and the
   declarations inside its block have no owner, so they bind **nothing**
   either. References to those names are reported as missing.

Only the resolver (`check/resolve.rs`) decides suppression. Remove any other
path that still suppresses by words (for example the legacy list of
unrecognized words passed from `lib.rs` into the checker).

## Make these agree with the rule

- `state_lines.rs`: `discarded_text_does_not_bind_names_in_the_checker`,
  `unrecognized_lines_are_kept_and_their_blocks_are_read_for_syntax`, and
  `recovery_suppresses_only_follow_on_diagnostics`. Under rule 3, the merged
  code currently suppresses a containment target (`Published`) that nothing
  declares: find why and fix the code; then set each test's expected
  diagnostics to what the rule gives, and say in a comment which rule each
  case exercises.
- The mistakes test case `set-field.concept ExtraWith` (`a label Text with`
  with nothing under it, then `unique label`): removing `with` is the only
  one-edit repair, so rule 1 applies and `unique label` must resolve. Today
  it gives an extra `UnknownUniqueField`; find why and fix it.
- Then run the mistakes test, lower its baselines to the new numbers (today:
  single 34, pair 0, schema 16), and report them.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No threads. No `unwrap`, `expect`, or
`panic` in library code. Use `~/.cargo/bin/cargo`. Do not commit, push, or
edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass with
no warnings; the eleven examples read and check with no diagnostics.

## Report back

What caused each difference, what you changed, the mistakes-test numbers, and
the `crates/spec/src` line count (4,854 now).
