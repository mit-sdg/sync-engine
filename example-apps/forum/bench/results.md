# Forum HTTP benchmark

The unrestricted comparison failed Commons’ correctness check. The main
tables report the error-free comparison with identical client-side
latest-feed admission limits. Both 15 s bounded runs completed with zero
errors. The 45 s bounded trial encountered Commons errors at 100 VUs.

The Rust forum runs flows one at a time on one writer thread and serves
HTTP and JSON with a separate asynchronous I/O thread. Both processes in the
single-core Commons configuration shared CPU 0, the same CPU assigned to
Rust in its run. Four-core Commons could use any of CPUs 0–3. The Bun load
generator used CPUs 4–7 in all three runs.

The single-core results compare both stacks under the same CPU budget.
Each level used a 5 s warm-up and admitted new requests
for 15 s before draining in-flight requests. Throughput includes
the drain. All HTTP population, sign-in, warm-up, and measured calls succeeded.

Every configuration admitted at most one latest-feed HTTP request at a time.
A virtual user waiting for that slot paused its cycle. Any intent still
waiting at the end of the window went unsent. HTTP latency starts at
dispatch. Feed admission wait and unsent counts are reported below.

## Throughput

| VUs | Rust 1 core req/s | Commons 1 core req/s | Rust / Commons at 1 core | Commons 4 cores req/s | Writes %, Rust / Commons 1 core / Commons 4 cores |
| ---: | ---: | ---: | ---: | ---: | --- |
| 1 | 193.42 | 1.04 | 185.11× | 1.04 | 20.01 / 20.00 / 23.53 |
| 10 | 231.14 | 2.92 | 79.08× | 2.87 | 20.01 / 23.08 / 23.08 |
| 50 | 221.59 | 8.80 | 25.17× | 9.52 | 20.11 / 19.88 / 19.88 |
| 100 | 264.01 | 12.48 | 21.16× | 13.97 | 20.03 / 23.10 / 24.17 |

## Per operation

Each cell gives successful requests per second, then p50 / p95 / p99 latency
in milliseconds, then sample count. Latency includes downloading and decoding
the JSON body. The 1-VU rows give sequential single-request latency in the
same mix. Every per-operation error count is zero. With small sample counts,
p95 and p99 often both equal the largest observed latency.

| VUs | Operation | Rust · 1 core | Commons · 1 core | Commons · 4 cores |
| ---: | --- | --- | --- | --- |
| 1 | Latest threads | 28.98 · 12.53 / 16.83 / 19.98 · n=435 | 0.16 · 5870.08 / 6363.44 / 6363.44 · n=3 | 0.12 · 7117.17 / 8370.65 / 8370.65 · n=2 |
| 1 | Open thread | 38.64 · 1.55 / 3.48 / 7.67 · n=580 | 0.21 · 101.67 / 121.14 / 121.14 · n=4 | 0.24 · 74.57 / 104.21 / 104.21 · n=4 |
| 1 | Thread unread count | 29.05 · 0.78 / 1.07 / 1.99 · n=436 | 0.16 · 30.57 / 154.12 / 154.12 · n=3 | 0.12 · 25.11 / 37.10 / 37.10 · n=2 |
| 1 | Notification inbox | 28.98 · 1.49 / 2.46 / 3.52 · n=435 | 0.16 · 107.19 / 109.56 / 109.56 · n=3 | 0.18 · 80.85 / 81.56 / 81.56 · n=3 |
| 1 | Own profile | 29.05 · 1.47 / 1.99 / 2.73 · n=436 | 0.16 · 19.60 / 31.01 / 31.01 · n=3 | 0.12 · 15.66 / 27.56 / 27.56 · n=2 |
| 1 | Reply | 19.32 · 14.55 / 20.09 / 27.76 · n=290 | 0.10 · 71.70 / 147.09 / 147.09 · n=2 | 0.12 · 91.73 / 97.48 / 97.48 · n=2 |
| 1 | Reaction | 9.73 · 6.61 / 12.10 / 17.79 · n=146 | 0.05 · 47.82 / 47.82 / 47.82 · n=1 | 0.06 · 22.78 / 22.78 / 22.78 · n=1 |
| 1 | Bookmark | 9.66 · 6.06 / 10.77 / 16.42 · n=145 | 0.05 · 25.52 / 25.52 / 25.52 · n=1 | 0.06 · 31.42 / 31.42 / 31.42 · n=1 |
| 10 | Latest threads | 34.41 · 24.92 / 54.14 / 97.87 · n=517 | 0.11 · 7054.40 / 10735.47 / 10735.47 · n=2 | 0.11 · 8260.65 / 9833.36 / 9833.36 · n=2 |
| 10 | Open thread | 46.19 · 21.92 / 47.33 / 64.77 · n=694 | 0.62 · 933.15 / 1178.82 / 1178.82 · n=11 | 0.61 · 460.10 / 805.27 / 805.27 · n=11 |
| 10 | Thread unread count | 34.67 · 19.84 / 45.17 / 95.74 · n=521 | 0.39 · 108.38 / 155.69 / 155.69 · n=7 | 0.39 · 55.66 / 69.64 / 69.64 · n=7 |
| 10 | Notification inbox | 34.74 · 19.84 / 44.53 / 55.47 · n=522 | 0.56 · 210.69 / 3346.38 / 3346.38 · n=10 | 0.55 · 136.19 / 1643.31 / 1643.31 · n=10 |
| 10 | Own profile | 34.87 · 19.84 / 42.79 / 100.17 · n=524 | 0.56 · 37.04 / 168.02 / 168.02 · n=10 | 0.55 · 32.73 / 112.27 / 112.27 · n=10 |
| 10 | Reply | 23.16 · 31.99 / 59.91 / 137.53 · n=348 | 0.39 · 252.42 / 527.48 / 527.48 · n=7 | 0.39 · 132.38 / 324.92 / 324.92 · n=7 |
| 10 | Reaction | 11.58 · 28.01 / 57.88 / 242.75 · n=174 | 0.17 · 43.72 / 49.78 / 49.78 · n=3 | 0.17 · 29.63 / 41.55 / 41.55 · n=3 |
| 10 | Bookmark | 11.51 · 25.40 / 51.71 / 127.84 · n=173 | 0.11 · 42.70 / 59.29 / 59.29 · n=2 | 0.11 · 32.61 / 47.24 / 47.24 · n=2 |
| 50 | Latest threads | 32.05 · 25.26 / 65.89 / 140.53 · n=482 | 0.05 · 18853.06 / 18853.06 / 18853.06 · n=1 | 0.06 · 17431.87 / 17431.87 / 17431.87 · n=1 |
| 50 | Open thread | 44.42 · 21.04 / 89.44 / 164.76 · n=668 | 2.07 · 3173.02 / 11051.63 / 11293.22 · n=39 | 2.24 · 1670.38 / 6320.65 / 6443.76 · n=39 |
| 50 | Thread unread count | 33.32 · 22.44 / 75.05 / 130.67 · n=501 | 1.70 · 596.14 / 1543.71 / 4614.65 · n=32 | 1.84 · 276.11 / 829.95 / 2635.69 · n=32 |
| 50 | Notification inbox | 33.05 · 20.45 / 61.86 / 116.42 · n=497 | 1.22 · 1478.88 / 9375.21 / 9377.76 · n=23 | 1.32 · 851.43 / 5205.14 / 5205.61 · n=23 |
| 50 | Own profile | 34.18 · 22.30 / 75.21 / 174.22 · n=514 | 2.02 · 225.46 / 952.89 / 955.81 · n=38 | 2.18 · 158.00 / 478.53 / 480.85 · n=38 |
| 50 | Reply | 22.01 · 34.03 / 103.42 / 189.99 · n=331 | 0.80 · 700.95 / 1913.45 / 1913.45 · n=15 | 0.86 · 369.48 / 1125.76 / 1125.76 · n=15 |
| 50 | Reaction | 11.24 · 28.18 / 65.29 / 127.99 · n=169 | 0.48 · 240.02 / 1171.29 / 1171.29 · n=9 | 0.52 · 123.62 / 635.70 / 635.70 · n=9 |
| 50 | Bookmark | 11.31 · 31.10 / 104.94 / 218.93 · n=170 | 0.48 · 220.85 / 1174.48 / 1174.48 · n=9 | 0.52 · 150.74 / 530.44 / 530.44 · n=9 |
| 100 | Latest threads | 37.75 · 20.56 / 55.26 / 126.34 · n=567 | 0.04 · 23233.41 / 23233.41 / 23233.41 · n=1 | 0.04 · 23686.57 / 23686.57 / 23686.57 · n=1 |
| 100 | Open thread | 53.53 · 21.15 / 172.48 / 249.88 · n=804 | 3.10 · 9217.59 / 11264.60 / 18742.85 · n=72 | 3.59 · 6982.82 / 8632.95 / 16834.13 · n=85 |
| 100 | Thread unread count | 40.08 · 20.39 / 160.67 / 255.88 · n=602 | 2.50 · 1371.60 / 2218.13 / 5604.53 · n=58 | 2.74 · 1001.20 / 1980.49 / 4413.28 · n=65 |
| 100 | Notification inbox | 40.08 · 21.09 / 164.52 / 239.23 · n=602 | 2.32 · 3101.87 / 16821.37 / 18332.92 · n=54 | 2.45 · 2122.70 / 14265.83 / 16350.95 · n=58 |
| 100 | Own profile | 39.68 · 19.72 / 143.87 / 250.28 · n=596 | 1.64 · 691.48 / 1329.27 / 1347.78 · n=38 | 1.77 · 544.52 / 1153.99 / 1263.46 · n=42 |
| 100 | Reply | 26.50 · 34.29 / 180.49 / 258.88 · n=398 | 1.33 · 3874.18 / 5700.84 / 6812.06 · n=31 | 1.60 · 2306.21 / 4289.37 / 4879.00 · n=38 |
| 100 | Reaction | 13.32 · 30.01 / 181.59 / 257.34 · n=200 | 0.86 · 646.08 / 1612.98 / 1751.20 · n=20 | 0.97 · 489.76 / 1383.72 / 1506.13 · n=23 |
| 100 | Bookmark | 13.05 · 24.90 / 174.76 / 261.26 · n=196 | 0.69 · 631.61 / 1877.82 / 1877.82 · n=16 | 0.80 · 434.59 / 1612.92 / 1612.92 · n=19 |

## Feed admission

Each cell gives p50 wait before dispatch in milliseconds and the number of
unsent latest-feed intents at the end of the measured window.

| VUs | Rust · 1 core | Commons · 1 core | Commons · 4 cores |
| ---: | --- | --- | --- |
| 1 | 0.01 ms · 0 unsent | 0.03 ms · 0 unsent | 0.03 ms · 0 unsent |
| 10 | 109.20 ms · 3 unsent | 0.42 ms · 9 unsent | 0.45 ms · 9 unsent |
| 50 | 1269.54 ms · 45 unsent | 2.01 ms · 49 unsent | 1.92 ms · 49 unsent |
| 100 | 2121.27 ms · 91 unsent | 5.40 ms · 50 unsent | 3.63 ms · 67 unsent |

## CPU, memory, and startup

Observed CPU is the average number of logical CPUs used during each mixed
interval. RSS is the highest simultaneous sum sampled every 500 ms and can include
shared pages in multiple processes. Startup
runs from process launch to HTTP readiness with seeded data. For Commons,
stack readiness includes starting MongoDB and HTTP readiness measures the
Bun launch after MongoDB is listening.

| Configuration | VUs | Rust CPU cores | Bun CPU cores | mongod CPU cores | Other activity on CPUs 0–7 | Peak RSS MiB | HTTP ready ms | Stack ready ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust · 1 core | 1 | 0.58 | — | — | 0.30 | 240.70 | 2673.56 | 2674.72 |
| Rust · 1 core | 10 | 0.65 | — | — | 0.32 | 242.89 | 3179.66 | 3180.05 |
| Rust · 1 core | 50 | 0.58 | — | — | 0.38 | 242.29 | 2982.86 | 2983.36 |
| Rust · 1 core | 100 | 0.66 | — | — | 0.18 | 244.16 | 3257.77 | 3258.23 |
| Commons · 1 core | 1 | — | 0.74 | 0.25 | 0.19 | 541.27 | 1910.80 | 3138.45 |
| Commons · 1 core | 10 | — | 0.74 | 0.26 | 0.37 | 606.20 | 1871.36 | 2939.80 |
| Commons · 1 core | 50 | — | 0.74 | 0.26 | 0.48 | 612.05 | 2947.65 | 4055.44 |
| Commons · 1 core | 100 | — | 0.73 | 0.27 | 0.19 | 643.23 | 2199.44 | 3311.24 |
| Commons · 4 cores | 1 | — | 0.87 | 0.35 | 0.32 | 529.04 | 1514.48 | 2603.94 |
| Commons · 4 cores | 10 | — | 0.83 | 0.41 | 0.29 | 636.36 | 1680.26 | 2914.28 |
| Commons · 4 cores | 50 | — | 0.94 | 0.52 | 0.27 | 619.57 | 1394.25 | 2491.69 |
| Commons · 4 cores | 100 | — | 1.03 | 0.62 | 0.52 | 684.90 | 1459.73 | 3012.94 |

The other-activity estimates subtract server and client process CPU from
aggregate busy time on CPUs 0–7. They include kernel work outside those
processes and accounting noise. The idle check samples the reserved CPUs for
two seconds before launch. A run is marked idle when every reserved CPU was
at most 5% busy during that sample. Load average covers all 16 CPUs, including
the CPUs assigned to other workers.

| Configuration | Reserved CPUs idle before launch | Busiest reserved CPU before launch | Load average before, 1 / 5 / 15 min | Load average after, 1 / 5 / 15 min |
| --- | --- | ---: | --- | --- |
| Rust · 1 core | Yes | 4.02% | 4.51 / 6.18 / 6.38 | 6.09 / 6.29 / 6.40 |
| Commons · 1 core | No | 7.18% | 6.09 / 6.29 / 6.40 | 13.40 / 8.71 / 7.24 |
| Commons · 4 cores | Yes | 3.02% | 12.40 / 8.59 / 7.21 | 8.65 / 7.82 / 7.10 |

## Sign-in and disk

Each virtual user signed in once before warming up at its concurrency level.
Sign-ins were sequential and are pooled across levels. The measurement
includes password verification and creation of a fresh session.

| Configuration | Logins | Sign-in p50 / p95 / p99 ms | Errors | Baseline allocated MiB | Baseline apparent MiB | Allocated MiB after 100 VUs |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| Rust · 1 core | 161 | 72.07 / 198.70 / 253.93 | 0 | 127.49 | 127.47 | 116.29 |
| Commons · 1 core | 161 | 75.83 / 118.71 / 206.39 | 0 | 212.15 | 212.05 | 212.89 |
| Commons · 4 cores | 161 | 113.25 / 141.46 / 200.38 | 0 | 212.15 | 212.05 | 212.92 |

Raw results and run start times.

- Rust · 1 core, 2026-12-08T05:38:25.980Z. [Raw JSON](reserved-bounded-rust.json.gz)
- Commons · 1 core, 2026-12-08T05:40:16.234Z. [Raw JSON](reserved-bounded-commons-single.json.gz)
- Commons · 4 cores, 2026-12-08T05:42:58.822Z. [Raw JSON](reserved-bounded-commons-multi.json.gz)

## Unrestricted admission trial

These are correctness observations from the short unrestricted trial. A level with warm-up errors did not enter measurement. An em dash denotes no measured interval.

| VUs | Configuration | Warm-up errors | Measured errors |
| ---: | --- | --- | --- |
| 1 | Rust · 1 core | 0 | 0 |
| 1 | Commons · 1 core | 0 | 0 |
| 1 | Commons · 4 cores | 0 | 0 |
| 10 | Rust · 1 core | 0 | 0 |
| 10 | Commons · 1 core | 0 | 0 |
| 10 | Commons · 4 cores | 0 | 0 |
| 50 | Rust · 1 core | 0 | 0 |
| 50 | Commons · 1 core | 0 | 41 latest (500) |
| 50 | Commons · 4 cores | 0 | 48 latest (500) |
| 100 | Rust · 1 core | 0 | 0 |
| 100 | Commons · 1 core | 18 latest (500) | — |
| 100 | Commons · 4 cores | 26 latest (500) | — |

HTTP 500 responses arrived after 30.0–39.3 s. This is consistent with the installed Commons gateway’s default 30 s request deadline.

Raw unrestricted runs.

- Rust · 1 core. [Raw JSON](reserved-default-rust.json.gz)
- Commons · 1 core. [Raw JSON](reserved-default-commons-single.json.gz)
- Commons · 4 cores. [Raw JSON](reserved-default-commons-multi.json.gz)

## Longer bounded trial

The longer trial used 8 s warm-up and 45 s admission with the same one-feed limit.
The longer comparison is void because at least one request failed.

| Configuration | Levels with errors | Warm-up errors | Measured errors |
| --- | --- | --- | --- |
| Rust · 1 core | None | 0 | 0 |
| Commons · 1 core | 100 VUs | 0 | 1 inbox (500), 1 latest (500), 2 thread (500) |
| Commons · 4 cores | 100 VUs | 0 | 1 latest (500) |

Raw longer trials include the load average and idle check for each configuration.

- Rust · 1 core. [Raw JSON](reserved-repeat-rust.json.gz)
- Commons · 1 core. [Raw JSON](reserved-repeat-commons-single.json.gz)
- Commons · 4 cores. [Raw JSON](reserved-repeat-commons-multi.json.gz)

## Short repeat

Repeating the original 5 s warm-up and 15 s admission completed with zero errors.

| VUs | Rust 1 core req/s | Commons 1 core req/s | Commons 4 cores req/s |
| ---: | ---: | ---: | ---: |
| 1 | 209.09 | 1.00 | 0.98 |
| 10 | 250.31 | 3.29 | 2.91 |
| 50 | 270.28 | 9.15 | 10.52 |
| 100 | 267.21 | 13.30 | 15.30 |

Raw short repeat.

- Rust · 1 core. [Raw JSON](reserved-confirmation-rust.json.gz)
- Commons · 1 core. [Raw JSON](reserved-confirmation-commons-single.json.gz)
- Commons · 4 cores. [Raw JSON](reserved-confirmation-commons-multi.json.gz)

## Method and limits

- One KVM VM with 16 logical CPUs reported as distinct cores, an Intel Xeon
  E5-2699 v4 at 2.20 GHz, 62.8 GiB RAM, Linux 6.8.0-147-generic, and ext4
  data storage on `/dev/vdb`. Background host activity was visible in the
  load averages recorded in the JSON. Pinning separates benchmark client and
  server CPUs. Other host workloads and VM scheduling can still affect timings.
- Requests use HTTP/1.1 over loopback without a proxy, TLS, or a browser
  frontend. The Bun client shares the host. Each virtual user waits for its
  previous call before sending another. This is a closed-loop concurrency
  benchmark, so the faster stack can execute a longer prefix of an otherwise
  identical operation stream. The measured mix and drain length can differ.
- Commons used Bun 1.4.0, sync-engine and sync-engine-http 1.0.0-beta.15,
  MongoDB driver 7.5.0, and standalone mongod 8.2.6. The backend ran with
  `NODE_ENV=production` and SMTP disabled. The source was the supplied
  Commons working tree at `78d7167` with local differences in the dependency
  pin and generated artifacts. The lockfile installed as supplied. Node
  v24.19.0 was available for tooling. The full Commons assembly includes LMS
  concepts and policies.
- Rust used the release build at `76d79768`, Rust/Cargo 1.100.1, and the
  format-3 file journal. Its HTTP writer queue was set to 128 to accommodate
  100 virtual users. The connection limit remained at its default of 128.
  Commons checks the session at the edge for every workload route. Rust's
  latest-feed and thread reads require no session. Own-profile, unread,
  inbox, and writes still use one.
- Each concurrency level starts from its own copy of the same stopped seed.
  The operating-system page cache was left in place. Startup includes
  replay for Rust and startup of the seeded MongoDB for Commons. Disk bytes
  include MongoDB's journal and preallocated files, and the Rust journal
  and any retained snapshots. MongoDB’s journal directory was about 201 MiB
  in the stopped baseline. The Rust seed had one snapshot and two log
  segments. MongoDB used standalone default write concern
  with journaling enabled. Commons engine logging was set to error level.
  Rust request logging remained enabled. Rust synchronizes each writing flow before
  replying. These acknowledgements provide different durability semantics.
- Students without course seats or roster permission read their own
  profiles on both stacks. At 1 VU, the request cycle visits each operation
  once before it starts repeating operations. The full cycle contains 20%
  writes. The observed write share can deviate in a short fixed-duration
  window, particularly when virtual users wait for feed admission.
- The dataset uses root-level replies, a thread-scoped unread-count request,
  and the signer's own profile. Both sides made the same logical seed choices.
  Wire identities, timestamps, salt, and session values are generated by the
  applications. Feed and inbox payloads carry each application's native date
  and identity formats.
