# Task: the workspace tests run fast locally

`cargo test --workspace` takes about 212 s on this 16-core VM with a warm
build. Two binaries dominate, because cargo runs test binaries one after
another:

- `example-apps/forum/tests/file_server.rs`, about 100 s. Almost all of it is
  `crash::acknowledged_writes_survive_30_kills`: 30 rounds, each running load
  for a random 0.2–2.7 s before the kill, then restarting and verifying.
- The forum's unit tests, about 68 s. Almost all of it is the `wire_replay`
  suites: each commons fixture replayed in process, with persistence, through
  background snapshots, and over HTTP. The slowest takes more than 60 s.

The rest of the workspace takes about 40 s.

## Goal

`cargo test --workspace` in under 60 s wall time on this VM with a warm
build, losing no coverage. Long runs move behind `#[ignore]`, where CI's
slow job and anyone who asks (`cargo test --workspace -- --include-ignored`)
still runs them.

## What to do

1. **Profile before changing anything.** Find where each slow test spends its
   time: fixed waits, repeated reopening, work that grows with the square of
   the steps, debug-build CPU. Report it.
2. **Crash test:**
   - The default run does a few rounds (say 5) with shorter, still random
     jitter, enough to land kills mid-write.
   - The 30-round run becomes `#[ignore]` beside the existing 300-round one.
   - Keep every assertion.
3. **Replays:**
   - Remove waste first (repeated reopening per step, sleeps, anything
     quadratic) without weakening what each check compares.
   - If a suite is still slow, keep the in-process replay and one persistence
     path in the default run, and put the full four-way replay behind
     `#[ignore]`.
   - Say exactly what moved.
4. **Build settings:** if debug-build CPU is a large part of the time,
   measure `opt-level = 1` for the test profile (or only for dependencies)
   against the extra build time, and adopt it only if the total wins.
5. **Anything else above about 5 s** gets the same treatment.

## Rules and done means

- Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
  dependencies.
- Don't commit, push, or edit `notes/`.
- **Report:**
  - the before and after times per binary;
  - the new default total;
  - the time for `-- --include-ignored`;
  - every test that moved behind `#[ignore]`.
- **Done means:** the default tests pass three runs in a row and the ignored
  ones pass once, plus clippy with `-D warnings`, `fmt --check`, and docs.
