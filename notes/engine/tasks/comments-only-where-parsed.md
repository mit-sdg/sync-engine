# Task: `--` comments only where text is parsed

The lead designer decided how `--` comments work:

- `--` to the end of the line is a comment in everything that is **parsed**:
  the header line, section keyword lines, state lines, actions, and queries.
- **Prose is kept exactly as written.** In the purpose and principle sections,
  and in the text after `Rule:` (at the top level of state or inside a block),
  `--` is ordinary text.
- A comment-only line in state still counts as blank (it never opens or closes
  a block, and never gets an indentation message).

Today `layout.rs` strips `--` from every line before it knows which section
the line is in, so `Lets authors share drafts -- privately` becomes
`Lets authors share drafts`, and `Rule: a score is 0--100` loses `--100`.

## What to change

Work in the worktree given in the message that sent you here, on its branch.
Read `AGENTS.md` first.

- Keep each line's full text (trailing spaces trimmed) in the layout reader,
  and remove comments only for the parsed parts. Find the simplest shape: for
  example, `Line` keeps its text and gains a method that returns the text
  without its comment, used for the header, section keywords, state lines
  (except after `Rule:`), and when building actions and queries; prose uses
  the full text. Whether a line is blank for indentation must not depend on
  the section in a way that makes the code tangled: a line that is empty, or
  only a comment, can still be treated as blank everywhere except in prose,
  where a `--` line is text. Choose what reads most simply and say what you
  chose.
- Positions in messages must not change for any existing input.
- Keep `Rule:` text as written, including a `--` in it, and trimmed of
  surrounding spaces as today.

## Tests

- Prose keeps `--`: `purpose` with `Lets authors share drafts -- privately`;
  `principle` with a line that starts with `--`.
- `Rule:` keeps `--`, at the top level and inside a block.
- State lines still drop end-of-line comments and comment-only lines; actions
  and queries still drop them.
- Existing tests and `.expected` files unchanged, unless a test asserted the
  old prose behavior (update it and say so).

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No `unwrap`, `expect`, or `panic`
in library code. Use `~/.cargo/bin/cargo`. Do not commit, push, or edit
`notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass with
no warnings; the eleven examples read and check with no diagnostics.

## Report back

Files changed, test count, the line count of `crates/spec/src` before and
after, and what shape you chose.
