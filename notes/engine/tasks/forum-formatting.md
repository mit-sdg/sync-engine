# Task: Formatting renders Markdown with established crates

Decided 2026-12-07: the forum's Formatting concept renders Markdown with
`pulldown-cmark` and sanitizes the HTML with `ammonia`, the closest Rust
equivalents of commons' `marked` and `sanitize-html`, instead of a
hand-written renderer. Read `AGENTS.md`, `crates/forum/README.md`, commons'
`src/concepts/formatting/` (its options and its sanitizer allowlist), and
the forum's `apps/forum/concepts/Formatting.concept`.

Work in `/mnt/dev-temporary/sync-engine/worktrees/formatting` (branch
`rust-engine-formatting`) with
`CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/formatting`.

- Replace the renderer in `crates/forum/src/formatting/` with the two crates,
  configured as close to commons as they allow (the Markdown extensions
  commons enables, the same allowed tags, attributes, and link schemes).
  State each crate's reason in `Cargo.toml` and the README.
- Keep every existing Formatting test passing; add tests for headings,
  lists, code, links, emphasis, and unsafe HTML being removed.
- List every rendering difference from `marked` you know of (for the fixture
  replay to expect).

Rules: `AGENTS.md`; only these two new dependencies; do not commit, push, or
edit `notes/`. Done means the workspace tests, clippy with `-D warnings`,
`fmt --check`, and docs pass. Report back with the configuration and the
known differences.
