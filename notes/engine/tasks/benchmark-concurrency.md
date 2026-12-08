# Task: the forum benchmark after group commit and parallel reads

The harness is `example-apps/forum/bench/` (read its `README.md` and
`results.md`); the earlier numbers are in `notes/engine/forum-comparison.md`
section 4. Group commit and parallel reads are merged, with the review fixes
(b29b36b4; journal format v4, so seed fresh stores). Rerun so the lead
designer's slides can show the new numbers honestly, all measured the same
day under the same conditions.

## Runs

Same data, workload, warm-up, duration, client cores, and the one-feed-at-a-
time limit as before, all at 1, 10, 50, and 100 users:

1. **Rust forum, 1 core** (the server process pinned to one core): now with
   group commit and one reader thread beside the writer.
2. **Rust forum, 4 cores** (pinned to four; reader threads: three).
3. **Commons main, 4 cores** (Bun and `mongod` on the same four cores), and
   **commons main, 1 core**, rerun the same day for a like-for-like table.
4. The ported commons version is not rerun; reuse its earlier numbers and
   label them as earlier.

Run nothing else on the machine meanwhile (no builds, no other agents'
tests); start only when the harness's idle check passes, and say if any
run missed it. Two runs per configuration at 100 users.

Report per configuration: throughput; read and write p50/p95/p99, over the
whole window and over requests started after its first 2 s; for the
Rust forum, writes per sync, syncs per second, and the share of writer time
in `fdatasync`; CPU used. Also the 1-user latency table (latest threads,
open a thread, inbox, reply) for the Rust forum, against the earlier one.

## Outputs

Update `example-apps/forum/bench/results.md` with a new dated section (keep
the earlier sections), raw JSON gzipped as before, and a short summary of
the headline numbers and anything surprising, with every caveat. Don't
change the engine, the forum, or commons. Don't commit or edit `notes/`.
