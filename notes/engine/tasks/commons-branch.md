# Task: the forum moves to a `rust` branch of the commons repository

**Changed by the lead designer while in progress:** the branch holds only the
Rust backend, at the repository root. The TypeScript app, frontend, demo,
benchmark, comparison notes, generated `client.ts`, and Bun CI are left out.
The sections below are the original brief; where they disagree, this note wins.

The forum app (`example-apps/forum` in sync-engine) is the forum part of
Commons running on the engine. It moves to its own home: the `rust` branch of
`mit-sdg/commons`, as the start of Commons on the engine. Later it grows into
features an installer can pick; this task only moves it and makes it stand on
its own.

## Where

- **Destination:** the clone at `/mnt/dev-temporary/sync-engine/commons-rust`,
  branch `rust` (made from commons `main`). The app goes in `rust/`, beside the
  TypeScript app, which stays as it is: the demo uses its frontend, and the
  benchmark compares against it.
- **Source:** `example-apps/forum` in
  `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon`, at commit `49f342a2`.
  Read it; don't change it.

## What to do

1. **Copy the crate to `rust/` and rename it to Commons:** package `commons`,
   `app/Commons.app` (`app Commons`), `app/Commons.flow`. Keep everything else
   the same, including the schema history (the app name isn't stored).
2. **Depend on the engine by git, pinned:**
   `engine = { git = "https://github.com/mit-sdg/sync-engine", rev = "49f342a273fcf944addba1b2f350053cc7223440" }`,
   and the same for `persistence`, `transport-http`, `codegen`, `app`,
   `composition`, and `concept`. `rust/` is its own package root, so put the
   settings it inherited there: edition, rust-version, the license from
   commons' `LICENSE`, and `[profile.test.package.scrypt] opt-level = 1`.
   Commit `Cargo.lock`.
3. **Tests about Commons stay; tests about the engine don't come along.**
   - **Keep:** what checks Commons' behavior. That means the concept and
     composition tests, the HTTP API, the client, notifications, paging,
     sessions and the mail and timer drivers, Commons' own schema history and
     its migrations, and the replay against Commons' wire fixtures (410 of 411
     steps still match).
   - **Leave out:** tests whose subject is the engine, especially those that
     include engine test-support files by path (`file_oracle.rs`,
     `persistence_rows.rs`): the crash kills, parallel reads, paused sync,
     million-row scale, request keys, and the persistence codec and schema
     description.
   - **Inside the replay,** drop the comparisons that only check that the
     engine's replay reproduces its live state (the oracle), and keep every
     comparison of Commons' answers.
   - Those engine tests stay in sync-engine until the engine's own example app
     takes them over. List exactly what you left out.
4. **No paths outside the repository.**
   - The demo serves the in-tree frontend (the repository root), not
     `~/Dev/commons`.
   - The benchmark runs the in-tree TypeScript app by default. Comparing
     against another Commons commit takes that checkout's path from an
     environment variable; document making one with `git worktree add`.
   - Links to engine docs become GitHub URLs at the pinned commit.
5. **The engine's notes about the forum move to `rust/docs/`,** with links
   fixed: `forum-port.md`, `forum-comparison.md`, `forum-before-after.md`,
   `forum-comparison-pr36-scope.md`, and `forum-comparison-pr59-scope.md` from
   `notes/engine/`. Copy them; don't delete them from sync-engine.
6. **The README (`rust/README.md`)** says what this is, in its own terms:
   Commons' forum on the sync engine, with the rest to follow. Then how to
   build, test, serve, run the demo, and run the benchmark. Then:
   - **"Using the engine":** the pinned git dependency, and how to move it to
     a newer commit.
   - **"Working on the engine at the same time":** an uncommitted
     `rust/.cargo/config.toml` with `[patch."https://github.com/mit-sdg/sync-engine"]`,
     one path entry per crate pointing at a local sync-engine checkout, run from
     `rust/`; delete it to return to the pinned commit.
   - Add `rust/.cargo/config.toml` and `rust/target/` to `.gitignore`.
   - The repository's root README gets one short paragraph pointing to `rust/`.
7. **CI:** don't change it. Report what `.github/workflows/ci.yml` runs and on
   which branches.

## Rules and done means

- **Building:** `CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/commons-rust`;
  scratch under `/mnt/dev-temporary/sync-engine/scratch/commons-rust`.
- **Checks:** from `rust/`, `cargo test` passes twice and the ignored tests
  pass once, plus clippy with `-D warnings`, `fmt --check`, and docs.
- **Build from the pinned engine:** verify the build really comes from the
  git dependency, not a local path.
- **Process:** don't commit or push, and no benchmarks.
- **Report:**
  - the layout;
  - the tests kept and left out;
  - every path or link changed;
  - what CI does.
