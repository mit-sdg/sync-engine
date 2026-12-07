# Task: extract the shared `source` crate from `concept`

Decided: `notes/compositions/03-naming-and-crates.md` (the crate map). Read it,
`AGENTS.md`, and `crates/concept/README.md`.

Three readers will share the same basics: `concept` (`.concept` files), `app`
(`.app` files), and `composition` (`.composition` files). All three files use
the same layout rules (two or four spaces per level, consistent within a file,
set by the first indented line; tabs rejected; `--` comments) and the same
diagnostic form (`line:column: severity: message`, then the hint indented on
the next line, with a stable kind per diagnostic).

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Create `crates/source`; change `crates/concept` to use it.

## What goes into `source`

Only what is genuinely the same for every reader:

1. **Positions:** a line and column (1-based, counting characters), and a
   positioned piece of text.
2. **Lines and layout:** splitting a file into lines with their indentation
   depth, finding the file's unit (two or four spaces), and reporting layout
   problems (tabs, an indentation that is not a multiple of the unit, a line
   indented too far). Comment handling is a small helper that removes a
   trailing `--` comment outside string literals; each language decides where
   it applies (in `.concept`, not in prose or `Rule:` text).
3. **Diagnostics:** severity, position, message, hint, and printing. The kind
   stays each language's own enum (`source` is generic over it, or each crate
   wraps the shared type; choose the simpler and say why).

Everything about SSF (grammar, recovery, checking, message wording) stays in
`concept`. One public entry point per crate still holds: `source` is a small
library of types and functions, documented as shared building blocks.

## Rules

- No change in behavior: every `concept` test and snapshot passes unchanged.
- Follow `AGENTS.md` (few, short comments; no `unwrap` in library code). No
  new dependencies.
- Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D
warnings`, `fmt --check`, `cargo doc --workspace --no-deps` pass with no
warnings.

## Report back

What moved into `source` (with its public API), what stayed, line counts of
`crates/source/src` and `crates/concept/src` before and after, and judgment
calls.
