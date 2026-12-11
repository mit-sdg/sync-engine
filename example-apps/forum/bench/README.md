# Forum HTTP benchmark

Run the same seeded forum workload against Commons on Bun and MongoDB and
the Rust forum server on its file journal. [Results](results.md) describes
the measured host, versions, and the limits of the comparison.

## Run all three configurations

Use the `rust-engine-bench` worktree at
`/mnt/dev-temporary/sync-engine/worktrees/bench` with the format-3 journal.
For a server built with the format-4 journal, seed a fresh baseline.
The launcher expects the read-only Commons checkout at `~/Dev/commons`,
Cargo at `~/.cargo/bin/cargo`, Bun and Node in `~/.local/node-v24.19.0/bin`,
and `~/.cache/mongodb-binaries/mongod-x64-ubuntu-8.2.6`. The launcher uses Linux
`taskset` with CPUs 0–7 available. Keep other workers on CPUs 8–15. Ports
37180 and 37182 on loopback must be free. Run the commands from the worktree
root. These commands reproduce the bounded comparison in the results.

```sh
BENCH_SERIAL_FEED=1 BENCH_SECONDS=15 BENCH_WARMUP_SECONDS=5 ./example-apps/forum/bench/run.sh rust trial
BENCH_SERIAL_FEED=1 BENCH_SECONDS=15 BENCH_WARMUP_SECONDS=5 ./example-apps/forum/bench/run.sh commons-single trial
BENCH_SERIAL_FEED=1 BENCH_SECONDS=15 BENCH_WARMUP_SECONDS=5 ./example-apps/forum/bench/run.sh commons-multi trial trial-commons-single/baseline
```

The Commons command copies the checkout to scratch and installs its locked Bun
dependencies. The Rust command builds the release server and compiles the
seed binary using a Cargo manifest generated in scratch. A command with no
baseline argument seeds fresh data. Each concurrency starts from a separate
copy of the stopped baseline. The launcher stops the servers after each
level and holds a lock across the whole run. The servers use CPU 0 in the
single-core configurations and CPUs 0–3 in multi-core Commons. The load generator uses
CPUs 4–7 throughout.

When all three JSON files have `"valid":true`, regenerate the tables with Bun.

```sh
~/.local/node-v24.19.0/bin/bun example-apps/forum/bench/report.ts trial
```

## Compare current Commons main with the port source

Clone Commons into the separate scratch checkout. The launcher installs the
locked dependencies there if needed. Set `BENCH_COMMONS_MAIN=1` for both runs
against that checkout.

```sh
git clone https://github.com/mit-sdg/commons.git /mnt/dev-temporary/sync-engine/scratch/bench/commons-main
export BENCH_SERIAL_FEED=1 BENCH_SECONDS=15 BENCH_WARMUP_SECONDS=5
BENCH_COMMONS_MAIN=1 ./example-apps/forum/bench/run.sh commons-single current
BENCH_COMMONS_MAIN=1 ./example-apps/forum/bench/run.sh commons-multi current current-commons-single/baseline
./example-apps/forum/bench/run.sh rust current
./example-apps/forum/bench/run.sh commons-single port
./example-apps/forum/bench/run.sh commons-multi port port-commons-single/baseline
~/.local/node-v24.19.0/bin/bun example-apps/forum/bench/report.ts current port
```

Main needs active student seats to publish to its Everyone audience. Its
seed also uses the current administrator assignment, profile fields,
migration setup and discussion-pin endpoint. Timed operation paths and the
seed's random choices are shared across versions. The report checks that
the three configurations and two port-source runs used the same timing and
seed inventory before printing a comparison. It accepts raw JSON or
gzip-compressed JSON.

## Profile the feed and journal sync

Use existing seeds and new labels. The profiler runs three sequential
latest-feed requests after one warm request. It enables MongoDB profiling
only inside the disposable database copy. The Rust trace runs the 100-user
mix and records time inside `fdatasync` and `fsync` on the writer.

```sh
BENCH_COMMONS_MAIN=1 BENCH_DIAGNOSTIC=feed-profile ./example-apps/forum/bench/run.sh commons-single main-profile current-commons-single/baseline
BENCH_DIAGNOSTIC=feed-profile ./example-apps/forum/bench/run.sh commons-single port-profile port-commons-single/baseline
BENCH_DIAGNOSTIC=sync-trace ./example-apps/forum/bench/run.sh rust sync-profile current-rust/baseline
BENCH_DIAGNOSTIC=no-sync ./example-apps/forum/bench/run.sh rust no-sync current-rust/baseline
BENCH_DIAGNOSTIC=sync-control ./example-apps/forum/bench/run.sh rust durable-control current-rust/baseline
```

The trace uses Linux `strace`. The no-sync run compiles a C shim that
returns success for the two sync calls in the disposable forum process.
This control keeps journal encoding and file writes and is **not durable**.
The durable control runs the same 100-user mix without a trace or shim.
Keep all diagnostic results separate from the main throughput table.

## Change timing or repeat from a seed

Each configuration defaults to 8 seconds of warm-up and 30 seconds of request
admission per level. Set `BENCH_WARMUP_SECONDS` and `BENCH_SECONDS` to
identical values for all three configurations. Use a new label for each
attempt. The run refuses to reuse an output file or run directory.

Run directories live under
`/mnt/dev-temporary/sync-engine/scratch/bench/<label>-<configuration>`. Their
`baseline/` directory contains the stopped seed, a logical-to-wire identity
map, and the seeded inventory. Pass a relative path to that directory as the
third launcher argument to reuse it. Do this with the same Commons sources
and lockfile or the same compatible Rust build that seeded it.

```sh
BENCH_SERIAL_FEED=1 BENCH_SECONDS=15 BENCH_WARMUP_SECONDS=5 ./example-apps/forum/bench/run.sh commons-single repeat trial-commons-single/baseline
BENCH_SERIAL_FEED=1 BENCH_SECONDS=15 BENCH_WARMUP_SECONDS=5 ./example-apps/forum/bench/run.sh rust repeat trial-rust/baseline
BENCH_SERIAL_FEED=1 BENCH_SECONDS=15 BENCH_WARMUP_SECONDS=5 ./example-apps/forum/bench/run.sh commons-multi repeat trial-commons-single/baseline
```

The harness writes `<label>-<configuration>.json` alongside these scripts. A
failed run records its error there and leaves child logs and data in scratch.
Check the failing level's `server.log`, `server.log.stderr`, and, for Commons,
`mongod.log`. Retry with a fresh label after resolving the failure. Scratch
can be removed after the processes exit and the seed and logs are no longer
needed.

## Run with unrestricted latest-feed admission

Without a client limit, every virtual user can dispatch a latest-feed
request immediately. Commons returned HTTP 500 for concurrent feed calls
in testing. The published gateway uses a 30-second deadline.

```sh
BENCH_SERIAL_FEED=0 BENCH_SECONDS=15 BENCH_WARMUP_SECONDS=5 ./example-apps/forum/bench/run.sh rust unrestricted trial-rust/baseline
BENCH_SERIAL_FEED=0 BENCH_SECONDS=15 BENCH_WARMUP_SECONDS=5 ./example-apps/forum/bench/run.sh commons-single unrestricted trial-commons-single/baseline
BENCH_SERIAL_FEED=0 BENCH_SECONDS=15 BENCH_WARMUP_SECONDS=5 ./example-apps/forum/bench/run.sh commons-multi unrestricted trial-commons-single/baseline
```

With `BENCH_SERIAL_FEED=1`, at most one latest-feed request is on the wire
at a time. Virtual users wait in FIFO order when that slot is occupied.
Intents still waiting when the admission window closes go unsent. The raw
output records those intents and the wait before each dispatched feed call.
Other routes keep their usual concurrency.

## Measure forum paging on Rust

Run from the repository root with a worktree-specific Cargo target and scratch
directory. The two modes run at 1 and 100 clients with the same mixed workload
and stopped seed. Paged requests send `limit: 20` for the first page of
`/threads/latest` and `/notifications/inbox`.

```sh
export BENCH_SCRATCH=/mnt/dev-temporary/sync-engine/scratch/forum-paging
export CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/forum-paging
export TMPDIR="$BENCH_SCRATCH"
export BENCH_SERIAL_FEED=1 BENCH_SECONDS=15 BENCH_WARMUP_SECONDS=5
BENCH_PAGING=unpaged ./example-apps/forum/bench/run.sh rust paging-unpaged-1
BENCH_PAGING=paged ./example-apps/forum/bench/run.sh rust paging-paged-1 paging-unpaged-1-rust/baseline
```

Use a new label for each repeat and pass the same baseline path. Paging runs
check for quiet reserved CPUs before measurement. The JSON reports benchmark
mode and route latency and throughput at each concurrency.

## Workload

The fixed PRNG seed is `0x5eedface`. The two seeders create 500 students and
one administrator directly through the concepts, then the shared HTTP
population pass creates 100 threads, 3,000 replies, 5,000 reactions, 200
bookmarks, 150 subscriptions, six tags with 100 applications, and five pins.
The five longest threads have 300, 250, 200, 150, and 100 replies. Replies
include occasional mentions and generate notifications through the normal
compositions. The HTTP pass checks each response and verifies the thread
inventory against the feed.

Each virtual user signs in once before the timed mix and sends its session
cookie on every call. At 1, 10, 50, and 100 users, each user issues one request
at a time. Its shuffled 20-operation cycle contains three latest feeds, four
thread reads, three thread unread counts, three inbox reads, three own-profile
reads, two replies, one reaction, and one bookmark. Reaction and bookmark requests
can toggle an earlier selection. Every configuration uses the same per-user
operation and target streams. Fixed-duration windows may reach different
points in those streams. Warm-up and measurement operate on separate
reaction and bookmark target ranges.

Latency includes reading and decoding the JSON response. Throughput includes
the time to drain requests already in flight at the end of the admission
window. Each request sample includes `startMs`, its dispatch time in milliseconds
from the start of its warm-up or measurement window. The raw JSON also
retains server-process CPU and RSS samples, start-up times, and allocated
and apparent data sizes.
It also records global load average, the pre-run idle check on CPUs 0–7, and
CPU time outside the measured processes on those cores.
Any error in the seed, warm-up, sign-ins, or measurement invalidates the run.
