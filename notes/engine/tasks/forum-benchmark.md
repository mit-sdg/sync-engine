# Task: the forum, one to one against commons

The lead designer presents tomorrow afternoon and needs **honest, repeatable
performance numbers**: commons' forum (TypeScript on the previous engine,
Bun, MongoDB) against the new forum (Rust, `transport-http`, the file
journal), on the same machine, with the same fake data and the same request
mix over HTTP. Correctness first: both servers must answer every benchmark
request successfully, or the run is void.

## Setting up both servers

- **Commons** (read-only at `~/Dev/commons`): copy it to
  `/mnt/dev-temporary/sync-engine/scratch/bench/commons` and install its
  dependencies there (`bun install`; if a private package cannot be fetched,
  point it at the local `~/Dev/sync-engine` build and say so). Run a real
  `mongod` from `~/.cache/mongodb-binaries/mongod-x64-ubuntu-8.2.6` with a
  data directory under the scratch path (journaling on, default write
  concern), and `bun src/start.ts` against it, in production mode as far as
  it allows. Record the versions.
- **The new forum:** `cargo build --release -p forum`; `serve` with a data
  directory under the scratch path (set `FORUM_CREATE_STORE=1` too, a flag
  landing in parallel; harmless before it does).
- Both behind no proxy, on loopback, one at a time (never both under load
  at once).

## The data (identical on both)

About 500 students and one admin; 100 threads with 3,000 replies spread
unevenly (a few long threads); 5,000 reactions; some bookmarks,
subscriptions, tags, and pins; notifications arising naturally. Users are
created directly through each side's concepts (the new forum: a small seed
binary using `app.without_reactions` or the writer handle, as the fixture
harness's `register-user` does; commons: a Bun script calling its concepts
as `tests/support/wire.ts` does); everything else through the HTTP requests
themselves, signed in as those users, so both run their real compositions.
One fixed seed; the same random choices for both.

## The workload

A load generator (one Bun script with a small adapter per server: base
path, identity spelling, error spelling, date format; nothing else may
differ) driving virtual users who sign in once, then loop over a forum mix:
the latest threads, open a thread, the unread count and inbox, a profile; and
about 20% writes (a reply, a reaction, a bookmark). Concurrency 1, 10, 50,
and 100 virtual users, a warm-up, then a fixed duration per level.

## Cores (decided by the lead designer, 2026-12-08)

The new forum has no parallel flow execution yet (one writer thread, one
async I/O thread). Commons runs JavaScript on one Bun event loop and overlaps
requests while waiting on a multi-threaded `mongod`. Runs, pinned with
`taskset`: (1) the new forum, the whole process on one core; (2) commons,
Bun and `mongod` together on that one core; (3) commons, multi-core, as it
runs in practice. The load generator runs on cores the server never uses.
Record each server's CPU use. Lead with 1 against 2, then 3 beside them.

## What to measure and report

- Per request kind and concurrency: throughput, and latency p50, p95, p99
  (client side), and the error count (must be zero).
- Sequential single-request latency for each kind (concurrency 1).
- Resident memory under load (commons: Bun plus `mongod`; ours: one
  process), CPU, data size on disk, and start-up time to readiness with the
  seeded data.
- Sign-in cost (both hash passwords; report it apart, since it dominates
  writer time on our side).
- The machine (16 cores, 62 GB), versions, and every caveat (one machine,
  loopback, client on the same host, commons' full app includes its LMS
  parts, the new forum's reads need no session).

Put the harness in `example-apps/forum/bench/` (the seed binary, the
generator, the adapters, and a `README.md` saying how to rerun it), the raw
results as JSON, and a short `results.md` with the tables. Make it rerunnable
with one command per side.

## Rules

Don't change commons' sources (adapters and seed scripts live in our
`bench/`). Don't change the forum's compositions or the engine; if
something is missing or broken, report it. Don't commit or edit `notes/`.
Keep scratch, data directories, and the commons copy under
`/mnt/dev-temporary/sync-engine/scratch/bench/`. Report the tables, the
caveats, and anything surprising, as soon as you have a first complete run;
then refine.
