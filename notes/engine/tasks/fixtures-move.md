# Task: move test data to `fixtures/` and the forum's source into its crate

Decided: `notes/compositions/03-naming-and-crates.md`, "Where files live".

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). A pure move: no behavior changes.

- `concepts/{examples,bad}` to `fixtures/concepts/{examples,bad}`;
  `apps/{examples,bad}` to `fixtures/apps/{examples,bad}`;
  `compositions/{examples,bad,grammar,commons}` to
  `fixtures/compositions/…`.
- `apps/forum/` to `crates/forum/app/` (`Forum.app` when it exists,
  `concepts/`, `compositions/`).
- Every path that names them follows: tests, build scripts, snapshot
  helpers, READMEs (root and crates), `AGENTS.md`. Use `git mv` so history
  follows the files.
- The root keeps only the README, the workspace files, `crates/`, and
  `notes/` (plus the toolchain file).

Do not edit `notes/` (I update the notes). Done means `~/.cargo/bin/cargo
test --workspace`, clippy with `-D warnings`, `fmt --check`, and docs pass,
and `rg -n '"(concepts|apps|compositions)/' crates` finds no old path. Report
back with what moved and anything left.
