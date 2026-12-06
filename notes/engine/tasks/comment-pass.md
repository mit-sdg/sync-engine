# Task: a comment pass over every crate

The lead designer tightened code guideline 8 (`AGENTS.md`): **few, short
comments.** A doc comment says what the item is and stops there. Code that
explains itself gets no comment. A line comment says why, only where the
reason is not obvious.

Their example of what to avoid:

```rust
/// Where something is in a `.concept` file. Lines and columns start at 1, and
/// columns count characters, not bytes.
```

Better: `/// A position in a `.concept` file.`

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`), over `crates/spec`, `crates/codegen`, `crates/engine`, and
`crates/examples-app`, including the comments `codegen` writes into generated
code (and their snapshots).

## What to do

- Shorten every doc comment to what the item is. Drop details that the type,
  the name, or the code already says, and asides ("not bytes", "for
  example …", restated rules).
- Delete comments that restate the code next to them.
- Keep a line comment only where it explains a non-obvious why, and make it
  one short sentence.
- Keep the crate-level `//!` doc for each crate's entry point to one or two
  sentences.
- Do not change code, names, behavior, or tests (other than regenerated
  snapshots of generated code, if its comments change). Rustdoc for public
  items must still build without warnings.

## Rules of the road

Follow `AGENTS.md`. Use `~/.cargo/bin/cargo`. Do not commit, push, or edit
`notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, `fmt --check`,
and `cargo doc --workspace --no-deps` pass with no warnings.

## Report back

Comment lines before and after, per crate (today: spec 154, codegen 30,
engine 20, examples-app 7), and a few before/after examples.
