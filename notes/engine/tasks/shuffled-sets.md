# Task: sets come back in shuffled order in debug builds

Decided by the lead designer on 2026-12-10 (`notes/ssf/discussion.md`, item
1). A `set` has no order (`notes/ssf/introduction.md`, section 3), but set
iteration is deterministic today (identity order), so code and tests can
quietly depend on creation order.

## What to build

- In builds with `debug_assertions` (so every test build, and never a
  release build), iterating a set yields its members in a shuffled order:
  owned sets, parameter sets, plain subsets, stages, and set fields. A `seq`
  keeps its order.
- The shuffle is seeded from the flow's seed, so a failure reproduces with
  the same seed and a test can pin it.
- Fix everything the shuffle exposes: a query that promises an order must
  produce it (sort, or the spec says `seq`); one that promises none is
  compared without order in tests (the forum's replay, the flow tree, and
  other snapshot tests must not depend on it).

## Done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new dependencies.
Don't commit, push, or edit `notes/`. No legacy code. Release builds behave
exactly as before. Workspace tests pass five runs in a row (so the shuffle
can't be lucky), plus clippy with `-D warnings`, `fmt --check`, docs. Report
every place that depended on set order and how you fixed it.
