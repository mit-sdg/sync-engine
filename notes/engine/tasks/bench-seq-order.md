# Task: benchmark seq order against the build before it

Two commits changed how the forum stores order: `b2821959` (seq order as
in-memory tags, journal format v6) and `707a908c` (seven forum sets became
seqs). Measure whether the forum got slower or its journal grew.

## What to run

- **Builds:** before = `9129200a`, after = `707a908c`. Give each its own git
  worktree under `/mnt/dev-temporary/sync-engine/worktrees/` (`bench-before`,
  `bench-after`) and its own `CARGO_TARGET_DIR`.
- **Workload:** the forum benchmark (`example-apps/forum/bench/README.md`),
  Rust only, one server core, at 1, 10, 50, and 100 clients, three runs per
  level and build. Each build seeds its own fresh baseline, because the
  journal formats differ.
- **Report the median of the three runs per level:**
  - requests per second;
  - read and write p50 and p99;
  - journal growth (MB/s);
  - server CPU.

  If a difference over 5% shows up, find which operations account for it
  (the per-operation tables).

## Rules and done means

- **Quiet machine:** the machine must be quiet. Check `pgrep -af "cargo|bench"`
  before each run and wait if anything else is building or benchmarking. Build
  both releases first, then run the benchmarks with nothing else running.
- **Results:** add a dated section to `example-apps/forum/bench/results.md` in
  its existing style. Don't edit `notes/`, and don't commit or push.
- **Cleanup:** when done, delete the run directories under
  `/mnt/dev-temporary/sync-engine/scratch/bench/` that this task created,
  keeping the `.json.gz` summaries the launcher copies into the repository if
  that's what earlier sections did.
- **Report:** the table, what changed and why, and the paths you created.
