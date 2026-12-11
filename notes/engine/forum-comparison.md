# Forum comparison with Commons

The comparisons use the revisions and counting boundaries named below. See
the [source examples](forum-before-after.md) for the declarations behind
the composition counts.

## 1. The backend by line count

Commons is at `78d7167` and the Rust forum is at `3522bf32`. Implementation
counts exclude blank lines, comments, and generated code. Specification
counts include every line. Commons' concept code includes its TypeScript
MongoDB implementations, registries, and errors. The Rust count includes
the handwritten implementations and value types.

### Totals

| Layer | Commons | New forum | Change |
|---|---:|---:|---:|
| Concept specifications (22 concepts; the port adds Hosting) | 1,906 | 1,040 | -45% |
| Concept code | 2,258 | 2,299 | +2% |
| Compositions, the 18 forum modules | 2,068 | 731 | -65% |
| Compositions, access (auth, policy, roles, session) | 505 | 118 | see note |

The access row includes course rules in Commons' `policy.ts` and `auth.ts`.
Assembly and transport code sit outside the table. The Rust app file has
25 lines and `computing.rs` has 95. Commons has 16 lines in
`application.ts`, 120 in `http-policy.ts`, and 85 in `edge.ts`.
The Rust HTTP contract is in `forum::http()`.

### By concept

| Concept | Spec, commons | Spec, new | Code, commons | Code, new |
|---|---:|---:|---:|---:|
| Authenticating | 109 | 60 | 197 | 215 |
| Bookmarking | 74 | 41 | 70 | 63 |
| Categorizing | 122 | 62 | 115 | 134 |
| Conversing | 119 | 66 | 204 | 162 |
| Flagging | 81 | 42 | 110 | 102 |
| Formatting | 54 | 27 | 55 | 110 |
| Hosting | 0 | 23 | 0 | 15 |
| Linking | 70 | 35 | 66 | 63 |
| Locking | 60 | 30 | 51 | 45 |
| Mailing | 83 | 45 | 134 | 92 |
| Notifying | 99 | 53 | 116 | 111 |
| Pinning | 86 | 49 | 90 | 104 |
| Posting | 77 | 39 | 97 | 77 |
| Profiling | 90 | 47 | 114 | 116 |
| Reacting | 84 | 46 | 93 | 120 |
| Resolving | 71 | 37 | 67 | 60 |
| Revising | 68 | 39 | 68 | 76 |
| Roling | 142 | 78 | 204 | 230 |
| Sessioning | 64 | 36 | 63 | 58 |
| Subscribing | 79 | 45 | 78 | 86 |
| Tagging | 103 | 53 | 107 | 123 |
| Tracking | 98 | 50 | 100 | 84 |
| Trashing | 73 | 37 | 59 | 53 |

### By composition module

| Module | Commons | New forum |
|---|---:|---:|
| auth (includes LMS rules) | 139 | 55 |
| bookmarks | 68 | 32 |
| categories | 117 | 42 |
| feed | 102 | 39 |
| fragments | 59 | 20 |
| hosting (the forum's identity) | 0 | 5 |
| links | 41 | 12 |
| moderation | 287 | 94 |
| notifications | 255 | 100 |
| pins | 109 | 31 |
| policy (includes LMS rules) | 258 | 20 |
| posts | 155 | 63 |
| profiles | 123 | 45 |
| purge | 34 | 20 |
| reactions | 60 | 23 |
| resolutions | 104 | 30 |
| revisions | 192 | 39 |
| roles | 85 | 36 |
| session | 23 | 2 |
| subscriptions | 120 | 41 |
| tags | 79 | 40 |
| threads | 118 | 44 |
| unread | 45 | 16 |

## 2. Replaying a Commons pull request (#36)

Public forum notifications include the triggering post's author and full
message in text and HTML. The author falls back to `@username` when a display
name is absent. HTML rendering preserves line breaks and escapes markup.
The patch comparison uses Commons at `5c9bbdb` and the Rust replay
`54da8f23..55179057`. [Commons PR #36](https://github.com/mit-sdg/commons/pull/36)

The [scope audit](forum-comparison-pr36-scope.md) identifies the Commons
lines for administrator previews, private audiences, assignment releases,
and delivery checks. The Rust feature count excludes shared computation
support for spelling wire identities (+38/−7 including its test) and
matching the baseline email's event, discussion, and link (+353/−65,
including 151 test lines and 88 generated lines).

| What changed (in scope) | Commons +/− (files) | New forum +/− (files) |
|---|---:|---:|
| Design notes and specifications | 22 / 6 (2) | 0 / 0 (0) |
| Concept code and registration | 2 / 0 (1) | 0 / 0 (0) |
| Compositions | 21 / 2 (1) | 13 / 3 (1) |
| Computations | 26 / 15 (1) | 52 / 5 (1) |
| **Design and implementation** | **71 / 23 (5)** | **65 / 8 (2)** |
| Generated files | 20 / 4 (1) | 38 / 32 (1) |
| Tests | 46 / 4 (2) | 86 / 8 (1) |

The design and implementation totals count 94 changed lines in Commons
and 73 in Rust. The Rust view gathers the post content and author for the
reaction. The rendering computations account for most of the Rust lines.

## 3. Replaying a Commons pull request (#59)

[Commons PR #59](https://github.com/mit-sdg/commons/pull/59) checks an inbox
row's subject and link directly, fetches mark-read and dismiss targets
individually, batches Tracking's seen-mark reads, and adds MongoDB indexes.
The comparison uses the Commons PR head `22700b6` and the Rust replay
`37bd48b9..83205127`. The [scope audit](forum-comparison-pr59-scope.md) lists the
excluded course indexes and browser polling change.

The Rust store indexes identity fields used by these queries and reads
Tracking's state in memory. The Rust patch covers visibility. The forum
checks the subject and any distinct link in the list, inbox, unread count,
mark-read, mark-all-read, and dismiss paths.

| What changed (in scope) | Commons +/− (files) | New forum +/− (files) |
|---|---:|---:|
| Design notes and specifications | 5 / 1 (2) | 6 / 0 (1) |
| Concept code (commons: indexes and queries; forum: one unread query) | 101 / 6 (5) | 31 / 0 (1) |
| Compositions | 22 / 12 (1) | 18 / 4 (2) |
| **Design and implementation** | **128 / 19 (8)** | **55 / 4 (4)** |
| Generated files | 30 / 18 (2) | 23 / 14 (1) |
| Tests | 154 / 2 (5) | 180 / 0 (2) |

Commons reports about 200 ms and 150 ms of main-thread CPU per badge
count on its base and PR trees, respectively, with 450 unread
notifications and 11 passes. In the single-core Rust in-process release
measurement, the baseline and visibility-check results are 0.11 and
0.27 ms for unread count, 1.8 and 3.3 ms for the list, and about 9.6 and
9.8 ms for the inbox. Marking one read takes under a microsecond. The
Rust seed has 64 users and 68,608 notifications. The measured user has
4,096 notifications, 1,024 unread. These workloads measure different
operations and data. The HTTP benchmark below uses a common workload.

## 4. Performance

The [benchmark results and raw data](../../example-apps/forum/bench/results.md)
record the setup for each table. The comparisons use loopback HTTP on a
16-vCPU Xeon E5-2699 v4 VM with ext4. The logical seed has about 500 users,
100 threads, 3,000 replies, and 5,000 reactions. The load generator uses
separate cores. Users sign in and then read the feed, threads, unread
count, inbox, and profile, or write replies, reactions, and bookmarks.
The requested mix is about 20% writes. The protocol admits one latest-feed
request at a time. The Rust server syncs writes before answering. Commons
uses MongoDB with journaling and its default write concern.

### Serial Rust build (`6f9fc53b`)

Commons main is at `7d5b55b`. The port source is the working copy based on
`78d7167` described in the benchmark results.

**Throughput, requests per second:**

| Users | New forum, 1 core | Commons main, 1 core | Commons main, 4 cores | Ported version, 1 core | Ported version, 4 cores |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 164 | 3.5 | 5.7 | 1.0 | 0.9 |
| 10 | 238 | 5.4 | 8.3 | 2.5 | 3.2 |
| 50 | 267 | 11.0 | 13.2 | 10.0 | 7.4 |
| 100 | 256 | 14.5 | 19.9 | 12.1 | 14.5 |

**Latency at one user, p50:**

| Request | New forum, 1 core | Commons main, 1 core | Commons main, 4 cores |
| --- | ---: | ---: | ---: |
| Latest threads | 13 ms | 1,394 ms | 717 ms |
| Open a thread | 1.7 ms | 127 ms | 73 ms |
| Notification inbox | 1.6 ms | 140 ms | 111 ms |
| Reply (a durable write) | 17.5 ms | 147 ms | 132 ms |

For one latest-feed request, MongoDB's profiler counts 9,909 operations
on the port source and 946 on Commons main. The respective request times
are about 6.5 s and 1.4 s. Commons main groups thread reads. The Rust
forum reads through its in-memory indexes.

At 100 users, the syscall trace attributes 29% of the writer's measured
time to 653 `fdatasync` calls. A control run with sync disabled measures 433 req/s,
74% more than the corresponding durable control. Password hashing costs
about 72–76 ms. Recorded peak memory is about 240 MiB for Rust and
540–690 MiB for Commons with Bun and MongoDB. The measured stores occupy
about 127 and 212 MiB respectively. Startup takes about 3 s each.

### Group commit and parallel reads (`b29b36b4`)

Commons main is at `7d5b55b2`. Two trials per configuration contribute
to the 100-user figures. The table reports requests per second.

| Users | New forum, 1 core | New forum, 4 cores | Commons main, 1 core | Commons main, 4 cores |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 212 | 194 | 5.2 | 6.0 |
| 10 | 325 | 371 | 6.8 | 10.1 |
| 50 | 344 | 408 | 11.9 | 14.2 |
| 100 | 344 | 380 | 17.0 | 23.7 |

At one user and one core, Rust and Commons median latencies in ms are
10 and 836 for the latest feed, 1.3 and 60 for opening a thread, 1.4 and
96 for the inbox, and 15.6 and 84 for a reply. Commons has 8 to 16 samples
of each operation. At 100 users, Rust read p99 is 44 ms on one core after
the first 2 s. The feed limit queues each user 1.6 to 1.8 s for the feed.
Without that limit, Rust alone measures 545 and 598 req/s on one and four
cores. In this build a reply journals the whole post order, a 67 KB order
record. The log fills a 64 MB segment about every 20 s, and checkpoints
pause writes about 1 s.

### Journal order edits (`cd3cc544` with creation-record and replay diagnostic changes)

This build journals order edits by member. A reply's mean change set is
4.6 KB, against 90 KB for the group-commit build. Log growth is about
one-twelfth as fast. The Rust values pool two trials per core count with
100 users and 15 s of request admission. The Commons cells use the
`7d5b55b2` results from the preceding table.

| At 100 users | New forum, 1 core | New forum, 4 cores | Commons main, 1 core | Commons main, 4 cores |
| --- | ---: | ---: | ---: | ---: |
| Requests/s | 501 | 491 | 17.0 | 23.7 |
| Read p99 after 2 s | 27 ms | 24 ms | 9,257 ms | 6,578 ms |
| Write p99 after 2 s | 35 ms | 35 ms | 4,909 ms | 3,068 ms |

The feed limit caps throughput in this workload. Each user waits over a
second for the feed slot.

### Sequence lookups and appends (`3e156051` implementation)

The optimized measurement build is based on `969ef3a6` and uses the
sequence lookup and append changes in `3e156051`. The five-pair recheck uses one server core and 15 s of request admission
per trial, after a 5 s warm-up. The two release builds use the same logical
inventory and one latest-feed request in flight. The cells show medians
across the five trials for each build.

| Users | Rust build | Requests/s | Read p99 | Write p99 |
| ---: | --- | ---: | ---: | ---: |
| 50 | `9129200a` | 423.99 | 34.52 ms | 48.49 ms |
| 50 | Optimized build | 435.73 | 35.15 ms | 48.34 ms |
| 100 | `9129200a` | 428.59 | 47.65 ms | 75.27 ms |
| 100 | Optimized build | 401.24 | 42.59 ms | 62.11 ms |

The throughput ranges overlap at both user counts. The initial
three-pair run measures 8.6% higher throughput for the optimized build at
100 users. The five-pair recheck measures 6.4% lower throughput and lower
median read and write p99s. The two sessions give different throughput
results at 100 users.
