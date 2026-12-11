# Forum HTTP benchmark

Same-day comparison on 2026-12-08. All five configurations completed the
bounded workload with zero errors at every level. The port-source columns
show the version from which the forum was ported.

The Rust forum runs flows one at a time on one writer thread and serves
HTTP and JSON with a separate asynchronous I/O thread. Both processes in the
single-core Commons configuration shared CPU 0, the same CPU assigned to
Rust in its run. Four-core Commons could use any of CPUs 0–3. The Bun load
generator used CPUs 4–7 throughout.

The single-core results use the same CPU budget.
Each level used a 5 s warm-up and admitted new requests
for 15 s before draining in-flight requests. Throughput includes
the drain. All HTTP population, sign-in, warm-up, and measured calls succeeded.

Every configuration admitted at most one latest-feed HTTP request at a time.
A virtual user waiting for that slot paused its cycle. Any intent still
waiting at the end of the window went unsent. HTTP latency starts at
dispatch. Feed admission wait and unsent counts are reported below.

## Throughput

Rates are completed HTTP requests per second. The next table shows the
percentage of completed requests that were writes.

| VUs | Rust · 1 core | Commons main · 1 core | Commons port source · 1 core | Commons main · 4 cores | Commons port source · 4 cores |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 164.45 | 3.52 | 0.96 | 5.68 | 0.89 |
| 10 | 237.92 | 5.43 | 2.48 | 8.30 | 3.15 |
| 50 | 266.84 | 10.96 | 10.00 | 13.16 | 7.42 |
| 100 | 256.10 | 14.52 | 12.06 | 19.87 | 14.47 |

| VUs | Rust · 1 core | Commons main · 1 core | Commons port source · 1 core | Commons main · 4 cores | Commons port source · 4 cores |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 20.06% | 20.75% | 20.00% | 21.59% | 23.53% |
| 10 | 20.03% | 22.09% | 23.64% | 21.60% | 23.08% |
| 50 | 20.06% | 19.10% | 19.88% | 19.60% | 19.76% |
| 100 | 20.15% | 23.53% | 22.97% | 22.86% | 24.36% |


## Latest-feed latency and MongoDB work

At one virtual user in the mixed workload, the median latest-feed HTTP
latency was as follows. The figures in parentheses are sample counts.

| Rust · 1 core | Main · 1 core | Port source · 1 core | Main · 4 cores | Port source · 4 cores |
| ---: | ---: | ---: | ---: | ---: |
| 0.013 s (n=369) | 1.394 s (n=7) | 6.469 s (n=3) | 0.717 s (n=13) | 8.995 s (n=2) |

A separate diagnostic profiled three sequential latest-feed requests on each
single-core Commons configuration after one warm request. Each returned all
100 conversations. The operation counts are MongoDB profiler records tagged
with the HTTP application's driver name. The diagnostic excludes the
profiling client and background reasoning collection traffic. Its timing
includes the cost of profiling.

| Commons version | Median operations per feed | Range | Median profiled HTTP latency |
| --- | ---: | ---: | ---: |
| Commons port source | 9,909 | 9,909–9,909 | 6.84 s |
| Commons main | 946 | 945–949 | 1.49 s |

The port source reads each conversation and visits its public posts to form
the reply count, latest activity and participants. The profiler recorded
3,207 node operations, 3,100
post operations and 3,100 trash operations
per request. Main fetches thread nodes and post metadata in groups and
computes those statistics from the resulting rows. Its median fell to
115 node operations, 109
post operations and 9 trash operations.
That averted about 90% of the
MongoDB operations in this seed. The current feed still performs access,
category, tag and other lookups. It also includes the read-ahead and query
cache changes, indexing work, and engine batching. This measures their
combined effect at current main. [PR #58](https://github.com/mit-sdg/commons/pull/58)
· [PR #59](https://github.com/mit-sdg/commons/pull/59)
· [PR #61](https://github.com/mit-sdg/commons/pull/61)

- [Port-source MongoDB profile](follow-profile-port-commons-single.json.gz)
- [Main MongoDB profile](follow-profile-main-commons-single.json.gz)

## Rust journal sync cost

The 100-user trace counted 653 successful `fdatasync` calls on
the writer. They occupied 4.39 seconds, or
29.2% of the measured interval.
The median call took 5.54 ms.
These are syscall wall times under `strace`, which adds overhead.

The non-durable control returned success from `fdatasync` and `fsync` in
the disposable server while retaining journal encoding and file writes.
An adjacent untraced durable control used the same seed and timing. The
non-durable control completed 74%
more requests per second than that durable control.

| Rust, 1 core, 100 VUs | Requests/s | Observed server cores |
| --- | ---: | ---: |
| Main durable benchmark | 256.10 | 0.64 |
| Durable control | 248.12 | 0.65 |
| Durable syscall trace | 214.84 | 0.65 |
| Sync calls elided · non-durable | 432.50 | 0.95 |

The trace's wall-time fraction and the control's throughput change describe
different quantities. Faster requests advance the virtual users further in
the mix, and the control continues to use the OS page cache and filesystem.

- [Durable control](follow-sync-control-rust.json.gz)
- [Durable syscall trace](follow-sync-trace-rust.json.gz)
- [Non-durable control](follow-no-sync-rust.json.gz)

## Per operation

Each cell gives successful requests per second, then p50 / p95 / p99 latency
in milliseconds, then sample count. Latency includes downloading and decoding
the JSON body. The 1-VU rows give sequential single-request latency in the
same mix. Every per-operation error count is zero. With small sample counts,
p95 and p99 often both equal the largest observed latency.

| VUs | Operation | Rust · 1 core | Commons main · 1 core | Commons port source · 1 core | Commons main · 4 cores | Commons port source · 4 cores |
| ---: | --- | --- | --- | --- | --- | --- |
| 1 | Latest threads | 24.60 · 13.29 / 17.98 / 21.04 · n=369 | 0.47 · 1393.66 / 2275.01 / 2275.01 · n=7 | 0.14 · 6469.35 / 6926.51 / 6926.51 · n=3 | 0.84 · 717.48 / 915.25 / 915.25 · n=13 | 0.10 · 8995.00 / 9158.27 / 9158.27 · n=2 |
| 1 | Open thread | 32.86 · 1.66 / 4.84 / 8.90 · n=493 | 0.73 · 126.98 / 197.83 / 197.83 · n=11 | 0.19 · 82.50 / 117.47 / 117.47 · n=4 | 1.10 · 72.77 / 115.27 / 115.27 · n=17 | 0.21 · 111.72 / 139.33 / 139.33 · n=4 |
| 1 | Thread unread count | 24.66 · 0.85 / 1.25 / 3.15 · n=370 | 0.53 · 55.47 / 155.03 / 155.03 · n=8 | 0.14 · 42.48 / 50.82 / 50.82 · n=3 | 0.84 · 63.46 / 156.54 / 156.54 · n=13 | 0.10 · 28.98 / 29.23 / 29.23 · n=2 |
| 1 | Notification inbox | 24.66 · 1.57 / 2.50 / 4.41 · n=370 | 0.53 · 139.79 / 214.34 / 214.34 · n=8 | 0.14 · 73.35 / 90.26 / 90.26 · n=3 | 0.84 · 110.57 / 173.79 / 173.79 · n=13 | 0.16 · 83.59 / 101.82 / 101.82 · n=3 |
| 1 | Own profile | 24.66 · 1.49 / 2.76 / 3.49 · n=370 | 0.53 · 21.99 / 82.39 / 82.39 · n=8 | 0.14 · 22.25 / 25.98 / 25.98 · n=3 | 0.84 · 28.40 / 35.43 / 35.43 · n=13 | 0.10 · 27.10 / 36.87 / 36.87 · n=2 |
| 1 | Reply | 16.46 · 17.52 / 27.54 / 44.92 · n=247 | 0.33 · 147.15 / 236.56 / 236.56 · n=5 | 0.10 · 75.32 / 117.09 / 117.09 · n=2 | 0.58 · 131.83 / 160.11 / 160.11 · n=9 | 0.10 · 68.70 / 77.06 / 77.06 · n=2 |
| 1 | Reaction | 8.27 · 8.16 / 16.89 / 21.52 · n=124 | 0.20 · 39.95 / 84.44 / 84.44 · n=3 | 0.05 · 24.66 / 24.66 / 24.66 · n=1 | 0.32 · 45.26 / 55.24 / 55.24 · n=5 | 0.05 · 39.71 / 39.71 / 39.71 · n=1 |
| 1 | Bookmark | 8.27 · 9.51 / 18.00 / 49.42 · n=124 | 0.20 · 62.23 / 75.98 / 75.98 · n=3 | 0.05 · 27.60 / 27.60 / 27.60 · n=1 | 0.32 · 42.91 / 49.12 / 49.12 · n=5 | 0.05 · 15.61 / 15.61 / 15.61 · n=1 |
| 10 | Latest threads | 35.41 · 26.09 / 55.24 / 80.96 · n=532 | 0.44 · 2323.60 / 3856.49 / 3856.49 · n=7 | 0.14 · 7501.36 / 8644.31 / 8644.31 · n=3 | 0.80 · 1195.08 / 2242.57 / 2242.57 · n=12 | 0.12 · 7264.55 / 9226.57 / 9226.57 · n=2 |
| 10 | Open thread | 47.80 · 23.61 / 50.95 / 66.66 · n=718 | 1.26 · 585.29 / 1787.23 / 2063.70 · n=20 | 0.54 · 699.30 / 956.21 / 956.21 · n=12 | 1.73 · 318.94 / 907.23 / 994.28 · n=26 | 0.67 · 495.96 / 755.92 / 755.92 · n=11 |
| 10 | Thread unread count | 35.68 · 20.90 / 39.85 / 48.30 · n=536 | 0.69 · 783.05 / 2433.44 / 2433.44 · n=11 | 0.32 · 82.87 / 129.10 / 129.10 · n=7 | 1.26 · 288.90 / 729.47 / 729.47 · n=19 | 0.42 · 73.82 / 105.89 / 105.89 · n=7 |
| 10 | Notification inbox | 35.61 · 21.56 / 46.61 / 56.53 · n=535 | 1.01 · 571.15 / 3969.91 / 3969.91 · n=16 | 0.45 · 176.03 / 2640.10 / 2640.10 · n=10 | 1.26 · 378.32 / 2442.46 / 2442.46 · n=19 | 0.61 · 153.82 / 1724.13 / 1724.13 · n=10 |
| 10 | Own profile | 35.75 · 18.56 / 42.21 / 56.17 · n=537 | 0.82 · 221.40 / 663.10 / 663.10 · n=13 | 0.45 · 28.00 / 172.84 / 172.84 · n=10 | 1.46 · 118.83 / 382.43 / 584.76 · n=22 | 0.61 · 37.99 / 135.64 / 135.64 · n=10 |
| 10 | Reply | 23.90 · 31.69 / 59.44 / 81.58 · n=359 | 0.76 · 1099.00 / 2245.53 / 2245.53 · n=12 | 0.36 · 130.47 / 399.15 / 399.15 · n=8 | 1.00 · 499.75 / 958.60 / 958.60 · n=15 | 0.42 · 111.36 / 351.61 / 351.61 · n=7 |
| 10 | Reaction | 11.85 · 24.56 / 57.51 / 107.72 · n=178 | 0.32 · 412.36 / 469.44 / 469.44 · n=5 | 0.14 · 46.26 / 46.38 / 46.38 · n=3 | 0.46 · 270.96 / 918.92 / 918.92 · n=7 | 0.18 · 29.05 / 44.05 / 44.05 · n=3 |
| 10 | Bookmark | 11.92 · 26.26 / 55.27 / 68.24 · n=179 | 0.13 · 447.39 / 791.90 / 791.90 · n=2 | 0.09 · 38.72 / 45.07 / 45.07 · n=2 | 0.33 · 233.82 / 357.45 / 357.45 · n=5 | 0.12 · 41.52 / 43.49 / 43.49 · n=2 |
| 50 | Latest threads | 39.30 · 22.84 / 49.24 / 65.46 · n=591 | 0.31 · 1823.43 / 8864.11 / 8864.11 · n=5 | 0.06 · 16597.59 / 16597.59 / 16597.59 · n=1 | 0.46 · 1274.12 / 7960.92 / 7960.92 · n=7 | 0.09 · 7590.23 / 14908.35 / 14908.35 · n=2 |
| 50 | Open thread | 53.59 · 19.46 / 47.31 / 83.96 · n=806 | 2.59 · 1341.38 / 2939.06 / 3594.47 · n=42 | 2.35 · 2940.43 / 10371.60 / 10571.04 · n=39 | 3.04 · 756.33 / 2317.14 / 3845.62 · n=46 | 1.73 · 2051.25 / 7158.85 / 7302.62 · n=39 |
| 50 | Thread unread count | 39.96 · 19.24 / 46.40 / 69.69 · n=601 | 2.03 · 1344.11 / 4164.75 / 4255.36 · n=33 | 1.93 · 448.51 / 1201.25 / 4324.27 · n=32 | 2.32 · 747.38 / 4135.95 / 5921.33 · n=35 | 1.42 · 352.61 / 828.70 / 2927.96 · n=32 |
| 50 | Notification inbox | 39.96 · 19.04 / 44.15 / 62.25 · n=601 | 1.60 · 1705.23 / 9987.30 / 9996.22 · n=26 | 1.39 · 1516.78 / 9073.22 / 9073.34 · n=23 | 1.98 · 1156.08 / 6448.25 / 6530.56 · n=30 | 1.02 · 1072.16 / 5981.89 / 5984.98 · n=23 |
| 50 | Own profile | 40.49 · 20.34 / 49.40 / 91.42 · n=609 | 2.34 · 383.13 / 545.97 / 715.67 · n=38 | 2.29 · 205.32 / 652.46 / 671.43 · n=38 | 2.78 · 232.99 / 433.08 / 440.49 · n=42 | 1.69 · 176.21 / 548.06 / 549.01 · n=38 |
| 50 | Reply | 26.53 · 29.81 / 54.96 / 85.41 · n=399 | 0.99 · 2120.12 / 3726.78 / 3726.78 · n=16 | 0.90 · 657.33 / 1681.96 / 1681.96 · n=15 | 1.26 · 1298.19 / 2322.37 / 2322.37 · n=19 | 0.67 · 439.46 / 1197.00 / 1197.00 · n=15 |
| 50 | Reaction | 13.43 · 23.75 / 46.72 / 77.82 · n=202 | 0.55 · 785.36 / 1196.41 / 1196.41 · n=9 | 0.54 · 161.53 / 840.40 / 840.40 · n=9 | 0.73 · 352.49 / 1164.32 / 1164.32 · n=11 | 0.40 · 172.18 / 687.17 / 687.17 · n=9 |
| 50 | Bookmark | 13.56 · 24.22 / 45.92 / 95.66 · n=204 | 0.55 · 721.77 / 1198.91 / 1198.91 · n=9 | 0.54 · 222.60 / 842.45 / 842.45 · n=9 | 0.60 · 504.20 / 1162.97 / 1162.97 · n=9 | 0.40 · 214.66 / 687.27 / 687.27 · n=9 |
| 100 | Latest threads | 36.88 · 20.84 / 53.60 / 163.73 · n=554 | 0.05 · 18719.97 / 18719.97 / 18719.97 · n=1 | 0.04 · 23454.33 / 23454.33 / 23454.33 · n=1 | 0.06 · 17609.34 / 17609.34 / 17609.34 · n=1 | 0.04 · 24393.90 / 24393.90 / 24393.90 · n=1 |
| 100 | Open thread | 51.66 · 21.18 / 167.74 / 204.20 · n=776 | 3.42 · 3609.33 / 5239.23 / 8383.58 · n=64 | 2.94 · 9975.74 / 12050.62 / 18434.14 · n=69 | 4.65 · 2088.02 / 3252.36 / 5715.21 · n=82 | 3.77 · 6035.54 / 7835.83 / 16280.66 · n=92 |
| 100 | Thread unread count | 39.14 · 19.16 / 164.35 / 210.09 · n=588 | 3.04 · 4629.21 / 7901.23 / 7975.00 · n=57 | 2.39 · 1329.53 / 2297.37 / 5356.40 · n=56 | 4.09 · 3272.35 / 5764.06 / 5888.56 · n=72 | 2.83 · 855.76 / 1729.39 / 3959.46 · n=69 |
| 100 | Notification inbox | 38.48 · 21.77 / 166.23 / 193.28 · n=578 | 2.67 · 5969.94 / 16673.62 / 18364.63 · n=50 | 2.30 · 3197.51 / 16326.91 / 17646.10 · n=54 | 3.63 · 4690.07 / 15242.25 / 17583.37 · n=64 | 2.46 · 1909.09 / 11882.53 / 15690.74 · n=60 |
| 100 | Own profile | 38.34 · 19.80 / 156.70 / 190.68 · n=576 | 1.92 · 646.46 / 865.52 / 869.21 · n=36 | 1.62 · 707.27 / 1521.32 / 1533.48 · n=38 | 2.89 · 341.57 / 697.34 / 710.13 · n=51 | 1.84 · 416.86 / 1160.23 / 1177.55 · n=45 |
| 100 | Reply | 25.76 · 34.57 / 178.97 / 209.42 · n=387 | 1.66 · 5654.30 / 7513.34 / 9068.10 · n=31 | 1.28 · 4187.89 / 6023.29 / 6903.05 · n=30 | 2.27 · 2782.13 / 5176.22 / 5725.01 · n=40 | 1.68 · 2492.22 / 4077.76 / 4600.69 · n=41 |
| 100 | Reaction | 12.98 · 28.55 / 176.94 / 215.80 · n=195 | 0.96 · 1090.63 / 1979.43 / 1979.43 · n=18 | 0.81 · 635.49 / 1969.50 / 1969.50 · n=19 | 1.25 · 730.59 / 1510.48 / 1593.06 · n=22 | 1.02 · 461.05 / 1444.50 / 1505.07 · n=25 |
| 100 | Bookmark | 12.85 · 27.20 / 164.47 / 203.58 · n=193 | 0.80 · 1167.74 / 2017.87 / 2017.87 · n=15 | 0.68 · 528.93 / 2068.16 / 2068.16 · n=16 | 1.02 · 789.62 / 1626.23 / 1626.23 · n=18 | 0.82 · 379.35 / 1481.63 / 1551.23 · n=20 |

## Feed admission

Each cell gives p50 wait before dispatch in milliseconds and the number of
unsent latest-feed intents at the end of the measured window.

| VUs | Rust · 1 core | Commons main · 1 core | Commons port source · 1 core | Commons main · 4 cores | Commons port source · 4 cores |
| ---: | --- | --- | --- | --- | --- |
| 1 | 0.01 ms · 0 unsent | 0.03 ms · 0 unsent | 0.04 ms · 0 unsent | 0.02 ms · 0 unsent | 0.03 ms · 0 unsent |
| 10 | 106.77 ms · 4 unsent | 6706.66 ms · 6 unsent | 8644.90 ms · 8 unsent | 4986.36 ms · 9 unsent | 0.46 ms · 9 unsent |
| 50 | 1096.29 ms · 44 unsent | 11683.38 ms · 47 unsent | 2.18 ms · 49 unsent | 11029.74 ms · 47 unsent | 2.40 ms · 49 unsent |
| 100 | 2129.44 ms · 92 unsent | 5.05 ms · 51 unsent | 7.07 ms · 49 unsent | 5.50 ms · 67 unsent | 6.50 ms · 73 unsent |

## CPU, memory, and startup

Observed CPU is the average number of logical CPUs used during each mixed
interval. RSS is the highest simultaneous sum sampled every 500 ms and can include
shared pages in multiple processes. Startup
runs from process launch to HTTP readiness with seeded data. For Commons,
stack readiness includes starting MongoDB and HTTP readiness measures the
Bun launch after MongoDB is listening.

| Configuration | VUs | Rust CPU cores | Bun CPU cores | mongod CPU cores | Other activity on CPUs 0–7 | Peak RSS MiB | HTTP ready ms | Stack ready ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust · 1 core | 1 | 0.53 | — | — | 0.26 | 179.85 | 2496.06 | 2496.55 |
| Rust · 1 core | 10 | 0.68 | — | — | 0.27 | 184.47 | 2378.29 | 2378.64 |
| Rust · 1 core | 50 | 0.68 | — | — | 0.18 | 185.41 | 2302.27 | 2302.77 |
| Rust · 1 core | 100 | 0.64 | — | — | 0.16 | 186.95 | 1895.90 | 1896.37 |
| Commons main · 1 core | 1 | — | 0.82 | 0.17 | 0.36 | 637.68 | 5389.67 | 6339.23 |
| Commons main · 1 core | 10 | — | 0.80 | 0.19 | 0.39 | 702.93 | 5247.66 | 6721.45 |
| Commons main · 1 core | 50 | — | 0.82 | 0.18 | 0.20 | 747.18 | 5274.66 | 6456.85 |
| Commons main · 1 core | 100 | — | 0.83 | 0.17 | 0.24 | 824.65 | 4646.49 | 5766.34 |
| Commons port source · 1 core | 1 | — | 0.74 | 0.26 | 0.22 | 523.15 | 1910.71 | 2988.19 |
| Commons port source · 1 core | 10 | — | 0.73 | 0.26 | 0.15 | 621.41 | 1900.44 | 2996.97 |
| Commons port source · 1 core | 50 | — | 0.73 | 0.27 | 0.18 | 600.55 | 1583.58 | 2534.25 |
| Commons port source · 1 core | 100 | — | 0.73 | 0.27 | 0.25 | 654.97 | 1984.25 | 3091.56 |
| Commons main · 4 cores | 1 | — | 1.21 | 0.43 | 0.25 | 637.26 | 4113.08 | 5325.28 |
| Commons main · 4 cores | 10 | — | 1.30 | 0.52 | 0.22 | 726.45 | 3591.92 | 4704.81 |
| Commons main · 4 cores | 50 | — | 1.30 | 0.48 | 0.19 | 751.83 | 3452.87 | 4471.24 |
| Commons main · 4 cores | 100 | — | 1.24 | 0.43 | 0.25 | 745.46 | 3639.12 | 4808.65 |
| Commons port source · 4 cores | 1 | — | 0.83 | 0.34 | 0.20 | 523.26 | 1703.45 | 2885.60 |
| Commons port source · 4 cores | 10 | — | 0.85 | 0.44 | 0.24 | 621.12 | 1141.93 | 2228.32 |
| Commons port source · 4 cores | 50 | — | 0.91 | 0.52 | 0.24 | 654.26 | 1852.71 | 2933.68 |
| Commons port source · 4 cores | 100 | — | 1.04 | 0.69 | 0.24 | 664.98 | 1296.10 | 2387.89 |

The other-activity estimates subtract server and client process CPU from
aggregate busy time on CPUs 0–7. They include kernel work outside those
processes and accounting noise. The idle check samples the reserved CPUs for
two seconds before launch. A run is marked idle when every reserved CPU was
at most 5% busy during that sample. Load average covers all 16 CPUs, including
the CPUs assigned to other workers.

| Configuration | Reserved CPUs idle before launch | Busiest reserved CPU before launch | Load average before, 1 / 5 / 15 min | Load average after, 1 / 5 / 15 min |
| --- | --- | ---: | --- | --- |
| Rust · 1 core | No | 8.72% | 3.11 / 5.67 / 6.12 | 3.88 / 5.22 / 5.92 |
| Commons main · 1 core | No | 6.12% | 6.40 / 5.52 / 5.78 | 10.36 / 8.10 / 6.75 |
| Commons port source · 1 core | Yes | 2.02% | 3.65 / 5.15 / 5.89 | 10.17 / 6.65 / 6.30 |
| Commons main · 4 cores | Yes | 4.57% | 9.93 / 8.04 / 6.74 | 6.06 / 7.34 / 6.66 |
| Commons port source · 4 cores | No | 5.10% | 10.17 / 6.65 / 6.30 | 4.60 / 5.63 / 5.97 |

## Sign-in and disk

Each virtual user signed in once before warming up at its concurrency level.
Sign-ins were sequential and are pooled across levels. The measurement
includes password verification and creation of a fresh session.

| Configuration | Logins | Sign-in p50 / p95 / p99 ms | Errors | Baseline allocated MiB | Baseline apparent MiB | Allocated MiB after 100 VUs |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| Rust · 1 core | 161 | 68.68 / 83.28 / 112.47 | 0 | 84.87 | 84.84 | 127.73 |
| Commons main · 1 core | 161 | 84.07 / 131.85 / 220.99 | 0 | 218.55 | 218.41 | 218.95 |
| Commons port source · 1 core | 161 | 68.51 / 104.43 / 182.26 | 0 | 212.15 | 212.05 | 212.91 |
| Commons main · 4 cores | 161 | 117.43 / 146.27 / 184.11 | 0 | 218.55 | 218.41 | 218.99 |
| Commons port source · 4 cores | 161 | 112.34 / 140.65 / 181.81 | 0 | 212.15 | 212.05 | 212.88 |

Raw results and run start times.

- Rust · 1 core, 2026-12-08T06:33:38.713Z. [Raw JSON](follow-main-rust.json.gz)
- Commons main · 1 core, 2026-12-08T06:20:36.385Z. [Raw JSON](follow-main-commons-single.json.gz)
- Commons port source · 1 core, 2026-12-08T06:37:38.033Z. [Raw JSON](follow-port-commons-single.json.gz)
- Commons main · 4 cores, 2026-12-08T06:31:23.804Z. [Raw JSON](follow-main-commons-multi.json.gz)
- Commons port source · 4 cores, 2026-12-08T06:40:17.276Z. [Raw JSON](follow-port-commons-multi.json.gz)

## Versions and setup differences

- **Rust forum.** Release build at `6f9fc53b`, with the notification
  visibility checks from the PR #59 replay and a freshly populated format-3
  journal. The writer remains serial. The HTTP queue holds 128 entries.
- **Commons main.** Clean GitHub checkout at `7d5b55b`, using the published
  sync-engine and sync-engine-http 1.2.0 packages. Production defaults
  enabled 32-row read-ahead, batched queries, and the since-dispatch query
  cache.
- **Commons port source.** The working copy at `78d7167` from which the forum
  was ported, with the same local lockfile and generated/source diff as the
  initial benchmark. It used sync-engine and sync-engine-http 1.0.0-beta.15.
  Its existing stopped seed was copied for these runs.
- Both Commons versions used Bun 1.4.0, the MongoDB driver 7.5.0, and
  standalone MongoDB 8.2.6 with journaling and default write concern.
  Rust used Rust/Cargo 1.100.1. Rust synchronizes a writing flow before
  returning its reply. The stacks therefore use different durability defaults.

Main requires a forum audience. The seeder enrolled the 500 student accounts
through Rostering as active students without sections, and thread creation
included `holders: ["standing:everyone"]`. This retained the intended set of
readers through the supported policy. Main's seeder runs migrations before
creating accounts, creates profiles with user and display name, and calls
`Roling.assign` in the `commons` context for the administrator. Production
startup uses a separate voucher secret. The same five threads were pinned
through `/discussions/pin`, which takes a conversation and assigns default
priority. The port source seeds pins through `/pins/pin` with a post, forum
scope and explicit priority.

The timed workload uses the same HTTP operations, virtual users, random
choices and cookie handling. Main's latest-feed contract now takes a session,
which the HTTP layer supplies from the existing cookie. Main checks audience
access and can include audience and staff-question fields in thread responses.
Unread counts and inboxes reflect current visibility. Main reads the private
profile email from the account when it forms the profile response. The shared seed verifies
100 threads, 3,000 replies and their per-thread counts, plus tag assignments.
Accounts, reactions, subscriptions, and bookmarks follow the same logical
inventory. Wire identities and timestamps are generated by each application.

## Scope

This is one KVM VM with 16 vCPUs, an Intel Xeon E5-2699 v4 at 2.20 GHz,
62.8 GiB RAM and ext4 storage. HTTP runs over loopback. Both Commons backends
include their full LMS assembly. SMTP and the current Commons reasoner
integration were disabled. Each level starts from a copy of a stopped seed.
The OS page cache is left in place. Benchmark processes are pinned, and the
idle check and CPU residuals show background VM activity separately from
the server process CPU.

Virtual users wait for their previous call. A slow stack can reach a shorter
prefix of the same request stream, and the feed limit can leave intents
waiting client-side. The tables report completed-request mix, feed wait,
and unsent feed intents. They include each implementation's authorization and
response formatting. The port source and Rust keep different journal layouts
and log-retention behavior, and MongoDB preallocates journal files.

## Earlier workload limits

The earlier benchmarks of the port source found HTTP 500s on the unrestricted
latest-feed workload at 50 and 100 users. The 45-second bounded trial also
produced errors on that version at 100 users. This comparison uses the earlier
error-free 15-second protocol with its one-feed limit. The short-run results
remain separate from claims about sustained or unrestricted traffic.
[Earlier single-core unrestricted trial](reserved-default-commons-single.json.gz)
· [Earlier four-core unrestricted trial](reserved-default-commons-multi.json.gz)


## 2026-12-08 · Group commit and parallel reads

At 100 users the Rust forum completed **343.76 requests/s on one core** and
**380.14 requests/s on four**. Commons main completed 16.97 and 23.65
under the respective CPU budgets. The four-core budget raised Rust throughput
by 10.6% and Commons main throughput by 39.4% in this run set.

### Throughput

Rates are completed requests per second. The 100-user cells pool two runs
by dividing total completions by total elapsed time. The port-source
columns reuse the earlier measurements above.

| Users | Rust · 1 core | Rust · 4 cores | Commons main · 1 core | Commons main · 4 cores | Port source · 1 core (earlier) | Port source · 4 cores (earlier) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 212.27 | 194.06 | 5.21 | 5.99 | 0.96 | 0.89 |
| 10 | 325.05 | 371.46 | 6.79 | 10.14 | 2.48 | 3.15 |
| 50 | 343.82 | 407.87 | 11.94 | 14.21 | 10.00 | 7.42 |
| 100 | 343.76 | 380.14 | 16.97 | 23.65 | 12.06 | 14.47 |

### Read and write latency

Latency cells show p50 / p95 / p99 in milliseconds. Reads pool latest
threads, open thread, unread count, inbox, and own profile. Writes pool
reply, reaction, and bookmark. The after-2-s columns select requests by
their dispatch offset. Their throughput denominator subtracts 2 s from
elapsed time, including the drain. The archived port-source runs precede dispatch-offset recording, so the
table includes their whole-window latency and CPU. Each virtual user waits
for its previous call. Different completion rates and the one-feed limit
can leave the stacks with different mixes of dispatched requests. The
percentiles pool those requests as observed.

| Configuration | Users | Req/s whole | Req/s after 2 s | Read whole (ms) | Write whole (ms) | Read after 2 s (ms) | Write after 2 s (ms) | Server CPU (cores) |
| --- | ---: | ---: | ---: | --- | --- | --- | --- | ---: |
| Rust · 1 core | 1 | 212.27 | 211.62 | 1.25 / 10.89 / 12.32 | 12.51 / 18.33 / 26.04 | 1.25 / 10.90 / 12.38 | 12.49 / 18.36 / 26.27 | 0.55 |
| Rust · 1 core | 10 | 325.05 | 321.44 | 14.69 / 35.79 / 47.63 | 27.03 / 57.90 / 102.18 | 14.57 / 35.59 / 60.04 | 27.10 / 59.75 / 104.88 | 0.77 |
| Rust · 1 core | 50 | 343.82 | 344.10 | 14.88 / 35.65 / 49.08 | 25.44 / 56.50 / 104.44 | 14.62 / 35.65 / 49.05 | 25.23 / 46.28 / 72.48 | 0.80 |
| Rust · 1 core | 100 | 343.76 | 329.28 | 15.70 / 39.46 / 57.53 | 29.92 / 312.71 / 460.24 | 14.30 / 36.99 / 44.37 | 27.43 / 62.06 / 85.75 | 0.82 |
| Rust · 4 cores | 1 | 194.06 | 195.76 | 1.53 / 11.88 / 13.99 | 12.68 / 19.03 / 28.29 | 1.55 / 11.88 / 13.98 | 12.68 / 19.04 / 27.87 | 0.56 |
| Rust · 4 cores | 10 | 371.46 | 358.24 | 6.96 / 27.33 / 35.35 | 19.25 / 38.18 / 224.70 | 6.29 / 27.61 / 35.47 | 19.50 / 38.40 / 871.06 | 1.01 |
| Rust · 4 cores | 50 | 407.87 | 398.79 | 9.44 / 29.44 / 35.04 | 19.92 / 201.12 / 989.81 | 9.15 / 29.92 / 35.31 | 20.64 / 224.56 / 1001.99 | 1.08 |
| Rust · 4 cores | 100 | 380.14 | 362.96 | 11.60 / 34.96 / 71.74 | 24.55 / 329.81 / 849.57 | 10.68 / 33.62 / 41.67 | 23.23 / 412.88 / 884.69 | 1.12 |
| Commons main · 1 core | 1 | 5.21 | 4.71 | 69.50 / 984.02 / 1194.80 | 60.64 / 145.73 / 145.73 | 69.50 / 1126.66 / 1194.80 | 30.90 / 145.73 / 145.73 | 0.99 |
| Commons main · 1 core | 10 | 6.79 | 6.47 | 472.98 / 1702.40 / 2990.84 | 760.16 / 1708.35 / 1734.26 | 398.65 / 1643.43 / 2077.36 | 665.40 / 1176.81 / 1198.93 | 1.00 |
| Commons main · 1 core | 50 | 11.94 | 9.31 | 858.14 / 3260.88 / 7861.31 | 864.28 / 2353.25 / 2504.45 | 616.38 / 1830.17 / 3258.84 | 809.75 / 2241.80 / 2324.28 | 1.00 |
| Commons main · 1 core | 100 | 16.97 | 12.12 | 3468.62 / 8990.97 / 16975.70 | 1794.03 / 6499.42 / 8411.10 | 2807.31 / 7104.58 / 9257.16 | 1293.38 / 4210.26 / 4909.05 | 1.00 |
| Commons main · 4 cores | 1 | 5.99 | 5.68 | 79.86 / 794.84 / 817.93 | 49.88 / 171.77 / 171.77 | 78.76 / 794.84 / 809.10 | 49.88 / 171.77 / 171.77 | 1.61 |
| Commons main · 4 cores | 10 | 10.14 | 9.34 | 252.99 / 1107.23 / 1514.55 | 341.96 / 729.46 / 748.58 | 234.82 / 1107.23 / 1514.55 | 320.09 / 655.50 / 681.80 | 1.87 |
| Commons main · 4 cores | 50 | 14.21 | 11.55 | 566.92 / 3009.86 / 6124.04 | 576.14 / 1945.00 / 2306.11 | 427.11 / 1546.19 / 2506.41 | 466.65 / 1561.78 / 1668.90 | 1.84 |
| Commons main · 4 cores | 100 | 23.65 | 18.96 | 2016.17 / 6049.35 / 15238.39 | 1297.01 / 3517.70 / 4301.86 | 1742.97 / 4955.79 / 6578.42 | 1052.39 / 2515.26 / 3067.74 | 1.76 |
| Port source · 1 core (earlier) | 1 | 0.96 | — | 73.35 / 6926.51 / 6926.51 | 27.60 / 117.09 / 117.09 | — | — | 1.00 |
| Port source · 1 core (earlier) | 10 | 2.48 | — | 164.72 / 6016.63 / 8644.31 | 90.63 / 399.15 / 399.15 | — | — | 1.00 |
| Port source · 1 core (earlier) | 50 | 10.00 | — | 845.10 / 5113.70 / 10571.04 | 336.85 / 1562.61 / 1681.96 | — | — | 1.00 |
| Port source · 1 core (earlier) | 100 | 12.06 | — | 2508.11 / 12005.87 / 17646.10 | 1705.19 / 5748.88 / 6903.05 | — | — | 1.00 |
| Port source · 4 cores (earlier) | 1 | 0.89 | — | 87.03 / 9158.27 / 9158.27 | 39.71 / 77.06 / 77.06 | — | — | 1.17 |
| Port source · 4 cores (earlier) | 10 | 3.15 | — | 135.64 / 1724.13 / 9226.57 | 52.01 / 351.61 / 351.61 | — | — | 1.29 |
| Port source · 4 cores (earlier) | 50 | 7.42 | — | 548.06 / 3584.37 / 7590.23 | 334.88 / 1156.61 / 1197.00 | — | — | 1.43 |
| Port source · 4 cores (earlier) | 100 | 14.47 | — | 1786.26 / 7705.48 / 15690.74 | 905.93 / 4006.19 / 4600.69 | — | — | 1.73 |

### Independent 100-user runs

Server CPU is process CPU time divided by wall time. Commons shares each
server CPU budget between Bun and MongoDB. The split below is Bun / MongoDB.

| Configuration | Run | Req/s | Read p50 / p95 / p99 (ms) | Write p50 / p95 / p99 (ms) | CPU (cores) |
| --- | ---: | ---: | --- | --- | --- |
| Rust · 1 core | 1 | 349.77 | 15.65 / 40.06 / 62.52 | 30.30 / 318.02 / 467.33 | 0.81 |
| Rust · 1 core | 2 | 338.07 | 15.81 / 38.93 / 49.32 | 29.65 / 303.72 / 401.18 | 0.83 |
| Rust · 4 cores | 1 | 383.23 | 11.67 / 35.13 / 41.59 | 25.71 / 355.30 / 972.33 | 1.15 |
| Rust · 4 cores | 2 | 377.03 | 11.49 / 34.72 / 97.16 | 23.55 / 329.72 / 693.83 | 1.10 |
| Commons main · 1 core | 1 | 18.32 | 3033.67 / 8184.14 / 16798.18 | 1746.60 / 5669.71 / 6966.54 | 0.83 / 0.17 |
| Commons main · 1 core | 2 | 15.70 | 3765.44 / 9189.11 / 17893.54 | 1872.48 / 6687.47 / 9010.78 | 0.83 / 0.17 |
| Commons main · 4 cores | 1 | 23.45 | 2021.15 / 5799.86 / 15468.55 | 1266.60 / 3256.72 / 4125.54 | 1.25 / 0.49 |
| Commons main · 4 cores | 2 | 23.86 | 1975.28 / 6612.01 / 15238.39 | 1298.49 / 3805.59 / 4720.60 | 1.26 / 0.52 |

### Rust journal sync

Writes per sync divides committed journal records by writer `fdatasync`
calls for commit batches in the indicated interval. Syncs/s counts those
calls by start time. Checkpoint publication calls are identified by their
following directory `fsync` and excluded from these two batch metrics.
The share in `fdatasync` includes all writer data sync calls overlapping
the interval, divided by interval wall time. The scratch harness measured
the real calls through a forwarding libc interposer. It buffered timestamps
and wrote them at process exit. Call timing includes interposer overhead.
Journal record times use milliseconds, so boundary counts can differ by a
record. The raw files also retain the shutdown batch counters for each
whole process, including sign-in and warm-up.

| Server cores | Users | Writes/sync whole | Syncs/s whole | Writer wall time in fdatasync whole | Writes/sync after 2 s | Syncs/s after 2 s | Writer wall time in fdatasync after 2 s |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | 1.00 | 42.6 | 29.5% | 1.00 | 42.4 | 29.6% |
| 1 | 10 | 1.56 | 41.8 | 38.9% | 1.56 | 41.2 | 39.5% |
| 1 | 50 | 1.58 | 43.4 | 35.0% | 1.55 | 44.2 | 34.3% |
| 1 | 100 | 1.75 | 39.8 | 31.8% | 1.63 | 40.1 | 32.0% |
| 4 | 1 | 1.00 | 38.9 | 27.5% | 1.00 | 39.1 | 26.7% |
| 4 | 10 | 1.61 | 46.4 | 39.4% | 1.60 | 44.9 | 39.0% |
| 4 | 50 | 1.75 | 47.1 | 36.9% | 1.75 | 46.1 | 36.0% |
| 4 | 100 | 1.87 | 40.7 | 32.9% | 1.78 | 40.2 | 32.3% |

At 100 users, removing the first 2 s cut one-core Rust write p99 from
460.24 to 85.75 ms. Four-core Rust write p99 remained at 884.69 ms after the
cut. Both four-core runs recorded a late checkpoint, with writer pauses
of 1,100 ms and 847 ms and publication near 13.8 s and 14.1 s,
respectively. The after-2-s read p99 was 41.67 ms on four cores. The
CPU and data-sync shares include checkpoint work.

### Rust latency at one user

Cells show p50 / p95 / p99 in milliseconds. The earlier Rust run used
one core and the format-3 journal with a sync per write.

| Operation | Earlier Rust · 1 core | Current Rust · 1 core | Current Rust · 4 cores |
| --- | --- | --- | --- |
| Latest threads | 13.29 / 17.98 / 21.04 | 10.20 / 12.39 / 14.88 | 11.15 / 14.10 / 18.61 |
| Open a thread | 1.66 / 4.84 / 8.90 | 1.34 / 2.53 / 4.46 | 1.65 / 3.16 / 5.57 |
| Notification inbox | 1.57 / 2.50 / 4.41 | 1.36 / 2.38 / 2.82 | 1.68 / 2.78 / 3.45 |
| Reply | 17.52 / 27.54 / 44.92 | 15.57 / 19.29 / 27.02 | 15.57 / 23.90 / 37.57 |


### Conditions and raw data

The runs used the same loopback workload and logical seed inventory as the
earlier comparison. The client used CPUs 4–7. One-core servers used CPU 0
and four-core servers used CPUs 0–3. The VM reported 16 vCPUs on an Intel Xeon E5-2699 v4 at 2.20 GHz
with ext4 on `/dev/vdb`. The Rust release build at `b29b36b4` used a fresh
format-4 seed, one or three reader threads, and the 64-write or 10 ms batch
limits. Commons main at `7d5b55b2` used a copy of the earlier stopped seed
and the same locked production setup with Bun 1.4.0 and MongoDB 8.2.6.
The MongoDB durability caveat above still applies. Each level used a
separate copy of its stopped seed, a 5 s warm-up, and 15 s of request
admission. The one-request latest-feed limit stayed in effect.

All sign-ins, warm-ups, and measured requests succeeded. The reserved
CPU idle check passed before every trial and stack launch. There were
7 busy preflight samples before those passes. During
measurement, CPU activity outside the sampled client and server processes
ranged from 0.06 to 0.21 cores. Results
describe one VM, one seeded workload, and these pinned CPU budgets.

- Rust · 1 core. [Full run](concurrency-r1-rust.json.gz) · [100-user repeat](concurrency-r1-repeat-rust.json.gz)
- Rust · 4 cores. [Full run](concurrency-r4-rust.json.gz) · [100-user repeat](concurrency-r4-repeat-rust.json.gz)
- Commons main · 1 core. [Full run](concurrency-c1-commons-single.json.gz) · [100-user repeat](concurrency-c1-repeat-commons-single.json.gz)
- Commons main · 4 cores. [Full run](concurrency-c4-commons-multi.json.gz) · [100-user repeat](concurrency-c4-repeat-commons-multi.json.gz)


### Rust-only diagnostic · concurrent latest-feed requests

**Not comparable to Commons, which fails concurrent feed requests.**
Four Rust trials used the same release binary and format-4 seed as the
bounded workload. Each trial used 100 users, a 5 s warm-up, a 15 s
admission window, and the same CPU pinning. The harness let every latest-feed
request dispatch as soon as its user reached it. All four trials passed
the reserved-core idle checks before launch and finished with zero errors.
There were 3 busy preflight samples before those passes.

The table pools two trials per CPU budget. The after-2-s rows select
requests by dispatch offset and subtract 2 s from elapsed time, which
includes in-flight drain. Batch metrics use the writer sync observations
and journal records in each interval. CPU is total server CPU time divided
by elapsed time. The after-2-s estimates interpolate the CPU sample at the
2 s boundary.

| Server cores | Window | Req/s | Read p50 / p95 / p99 (ms) | Write p50 / p95 / p99 (ms) | Writes/sync | Server CPU (cores) |
| ---: | --- | ---: | --- | --- | ---: | ---: |
| 1 | Whole | 544.59 | 53.05 / 116.29 / 165.38 | 677.62 / 1304.80 / 1543.45 | 3.65 | 0.95 |
| 1 | After 2 s | 497.63 | 50.35 / 94.50 / 121.96 | 719.60 / 1348.04 / 1548.16 | 3.53 | 0.94 |
| 4 | Whole | 597.94 | 39.04 / 93.41 / 141.84 | 604.37 / 1208.24 / 1411.20 | 4.17 | 1.66 |
| 4 | After 2 s | 569.44 | 39.17 / 83.64 / 118.47 | 634.07 / 1314.93 / 1414.35 | 4.13 | 1.64 |

Removing the feed limit raised pooled throughput by 58.4% on one core
and 57.3% on four cores relative to the bounded Rust runs. Four cores
still added 9.8% throughput over one core with concurrent feeds. Both
CPU budgets also saw higher read and write latency. After the first 2 s,
write p99 remained above 1.4 s with concurrent feeds.

#### Checkpoint trigger and estimated interval

The default checkpoint threshold is 64,000,000 appended journal bytes.
The scheduler checks about once per second and checkpoints when the byte
limit is reached or the oldest retained log record is a day old. The table
below uses format-4 frame sizes, including their prefixes, for commits
inside the measured windows. Estimated intervals divide 64,000,000 bytes
by each measured growth rate. They assume an empty log after checkpoint
and sustained growth at that rate. Sign-ins and warm-up had already
appended part of the log when each measured window began.

| Workload at 100 users | Server cores | Journal records/s | Log growth (decimal MB/s) | Estimated seconds per 64 MB |
| --- | ---: | ---: | ---: | ---: |
| One feed at a time | 1 | 69.6 | 3.14 | 20.4 |
| One feed at a time | 4 | 76.1 | 3.46 | 18.5 |
| Concurrent feeds | 1 | 110.9 | 5.40 | 11.8 |
| Concurrent feeds | 4 | 121.8 | 6.10 | 10.5 |


The bounded four-core checkpoint pauses came from crossing the byte limit
during measurement. Journal frames put the crossings at 12.35 s and
12.46 s, and the scheduler reported 65.23 MB and 66.96 MB when it ran.
The oldest log records were about 4 and 11 minutes old at the crossings,
well below the one-day age limit. Both concurrent-feed runs on each CPU
budget also crossed the byte limit during measurement and each saved one
checkpoint. Crossings occurred at 5.15–5.85 s on one core and 4.45–4.53 s
on four. The observed checkpoint pauses were 0.71–0.87 s and 0.75–0.85 s,
respectively.

- Rust · 1 core. [Run 1](concurrency-unrestricted-one-1-rust.json.gz) · [Run 2](concurrency-unrestricted-one-2-rust.json.gz)
- Rust · 4 cores. [Run 1](concurrency-unrestricted-four-1-rust.json.gz) · [Run 2](concurrency-unrestricted-four-2-rust.json.gz)

## 2026-12-08 · Journal order edits (format 5)

At 100 users, the Rust forum completed **501.24 requests/s on one core**
and **490.72 on four cores**. The earlier format-4 Rust runs completed
343.76 and 380.14 requests/s. The Commons main rows below reuse the
100-user results from [Group commit and parallel reads](#2026-12-08--group-commit-and-parallel-reads).

Two Rust trials per CPU budget ran on the same 16-vCPU Xeon E5-2699 v4
host with ext4 on `/dev/vdb`. The format-5 release build used
`cd3cc544` plus the creation-record and replay
diagnostic changes. Each trial copied the stopped format-5 seed with
the same logical inventory as the earlier comparison. The server used CPU 0
or CPUs 0–3, and the load generator used CPUs 4–7. The warm-up lasted 5 s,
and the load generator admitted requests for 15 s with one latest-feed
request in flight. All sign-ins, warm-ups, and measured requests succeeded.
The reserved-core idle checks passed before each launch. Activity on
reserved cores outside the sampled processes ranged from 0.09 to
0.15 cores during measurement.

### Throughput and latency

Rates include in-flight drain. The after-2-s window selects samples by
dispatch offset and subtracts 2 s from measured elapsed time. Percentiles
pool requests across both trials for each configuration.

| Configuration | Req/s whole | Req/s after 2 s | Read whole (ms) | Write whole (ms) | Read after 2 s (ms) | Write after 2 s (ms) |
| --- | ---: | ---: | --- | --- | --- | --- |
| Rust v5 · 1 | 501.24 | 485.94 | 12.03 / 24.63 / 40.41 | 14.82 / 33.56 / 53.77 | 11.74 / 20.89 / 27.15 | 14.40 / 25.55 / 35.23 |
| Rust v5 · 4 | 490.72 | 475.14 | 8.59 / 21.49 / 31.23 | 13.74 / 29.62 / 49.79 | 7.78 / 17.35 / 23.72 | 13.36 / 23.73 / 35.45 |
| Commons main · 1 | 16.97 | 12.12 | 3468.62 / 8990.97 / 16975.70 | 1794.03 / 6499.42 / 8411.10 | 2807.31 / 7104.58 / 9257.16 | 1293.38 / 4210.26 / 4909.05 |
| Commons main · 4 | 23.65 | 18.96 | 2016.17 / 6049.35 / 15238.39 | 1297.01 / 3517.70 / 4301.86 | 1742.97 / 4955.79 / 6578.42 | 1052.39 / 2515.26 / 3067.74 |

| Rust v5 server cores | Run | Req/s | Read p50 / p95 / p99 (ms) | Write p50 / p95 / p99 (ms) | Server CPU (cores) |
| ---: | ---: | ---: | --- | --- | ---: |
| 1 | 1 | 499.64 | 11.96 / 26.57 / 41.02 | 14.65 / 33.95 / 60.43 | 0.85 |
| 1 | 2 | 502.84 | 12.10 / 23.90 / 40.41 | 15.02 / 32.19 / 52.19 | 0.86 |
| 4 | 1 | 475.68 | 8.92 / 22.66 / 34.26 | 14.31 / 36.93 / 80.95 | 1.06 |
| 4 | 2 | 505.76 | 8.30 / 20.64 / 30.28 | 13.34 / 25.09 / 47.22 | 1.11 |

### Journal growth and sync

Frame sizes include the 28-byte prefix. Growth uses commits timestamped
inside the measurement window. Writes per sync divides journal records by
commit-batch `fdatasync` calls. Checkpoint rates project sustained growth
at the default 64,000,000-byte threshold. The four measured Rust trials
recorded zero checkpoints.

| Server cores | Growth whole (MB/s) | Growth after 2 s (MB/s) | Projected checkpoints/hour at whole-window rate | Writes/sync whole | Writes/sync after 2 s |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.248 | 0.239 | 13.95 | 1.64 | 1.56 |
| 4 | 0.243 | 0.233 | 13.65 | 1.64 | 1.55 |

Frame sizes by request pool the whole measurement windows on both CPU
budgets. The raw archives include each measured commit's `frameBytes`.

| Request | Change sets | Mean bytes per change set | Smallest–largest (B) |
| --- | ---: | ---: | ---: |
| `replyToThread` | 2,999 | 4,594.09 | 2,804–10,284 |
| `addReaction` | 1,495 | 326.94 | 326–328 |
| `removeReaction` | 4 | 165.00 | 165–165 |
| `saveBookmark` | 1,468 | 310.94 | 310–312 |
| `unsaveBookmark` | 12 | 170.00 | 170–170 |

- Rust v5 · 1 core. [Run 1](order-edits-one-1-rust.json.gz) · [Run 2](order-edits-one-2-rust.json.gz)
- Rust v5 · 4 cores. [Run 1](order-edits-four-1-rust.json.gz) · [Run 2](order-edits-four-2-rust.json.gz)

## 2026-12-10 · Seq order and the forum (formats 5 and 6)

Format 6 completed **6.9% fewer requests/s at 1 user** and **8.3% fewer
at 100 users**. At 100 users, read p99 rose 22.2% and write p99 rose 24.8%.
Journal growth ranged from 4.0% lower to 4.7% higher across the four levels.

### Conditions

The release builds were `9129200a` (format 5) and `707a908c` (format 6),
built with rustc 1.100.1. The comparison includes both the engine's
in-memory seq order and the forum's seven set-to-seq changes. Both ran on
the same 16-vCPU Xeon E5-2699 v4 VM with ext4 on `/dev/vdb`. The server
used CPU 0 and the Bun 1.4.0 client used CPUs 4–7. Each build seeded a
fresh store with the same logical inventory. Each level copied that
build's stopped baseline, used a 5 s warm-up and 15 s of request admission,
and allowed one latest-feed request in flight. Three trials per build ran
in alternating order. All sign-ins, warm-ups, and measured requests succeeded.

The process check found no other builds or benchmarks before each trial.
All six trials passed the external reserved-core preflight after one busy
sample was retried. In the launcher's second idle sample, the first v5
trial recorded 8% activity on CPU 3, outside the server and client affinity
masks. During measurement, activity on CPUs 0–7 outside the sampled server
and client ranged from 0.02 to 0.22 cores in 23 of 24 windows. The third v6
10-user window recorded 0.55 cores. Its throughput was the highest of the
three v6 trials at that level.

### Throughput, latency, journal growth and CPU

Cells show v5 → v6 and the relative change. Each value is the median of
three trial statistics for that level. Latency percentiles use the full
measurement window and group requests by read or write within each trial.
Throughput includes in-flight drain. Journal growth sums the bytes of
commits timestamped in the same window, including the 28-byte frame
prefixes and background mail commits. MB is decimal. Server CPU is process
CPU time divided by elapsed time. None of the measured stores had a checkpoint.

| Users | Req/s | Read p50 (ms) | Read p99 (ms) | Write p50 (ms) | Write p99 (ms) | Journal (MB/s) | Server CPU (cores) |
| ---: | --- | --- | --- | --- | --- | --- | --- |
| 1 | 164.98 → 153.65 (-6.9%) | 1.50 → 1.64 (+8.9%) | 18.21 → 19.43 (+6.7%) | 9.59 → 10.20 (+6.3%) | 26.07 → 25.59 (-1.8%) | 0.174 → 0.171 (-1.4%) | 0.416 → 0.421 (+1.3%) |
| 10 | 402.50 → 401.07 (-0.4%) | 14.78 → 14.60 (-1.3%) | 37.82 → 36.37 (-3.8%) | 20.63 → 20.56 (-0.3%) | 56.52 → 57.02 (+0.9%) | 0.407 → 0.426 (+4.7%) | 0.848 → 0.853 (+0.6%) |
| 50 | 411.98 → 392.61 (-4.7%) | 14.53 → 14.99 (+3.1%) | 40.01 → 39.21 (-2.0%) | 20.49 → 20.75 (+1.3%) | 53.34 → 58.54 (+9.7%) | 0.433 → 0.437 (+1.0%) | 0.847 → 0.862 (+1.9%) |
| 100 | 433.69 → 397.80 (-8.3%) | 14.35 → 15.56 (+8.5%) | 43.07 → 52.65 (+22.2%) | 20.67 → 20.96 (+1.4%) | 69.84 → 87.18 (+24.8%) | 0.449 → 0.431 (-4.0%) | 0.855 → 0.877 (+2.6%) |

### Per-operation throughput and latency

Cells use the same median-of-three method. The one-user latest feed had
the largest p50 increase in milliseconds, from 11.76 to 13.06 ms.
It accounted for roughly half the increase in time per completed request
at that level, using the change in median mean feed latency and its 15%
share of the request mix. The rate fell across the mix because each user
issued requests sequentially.

At 50 users, reactions and bookmarks accounted for most of the additional
writes above the old aggregate p99 threshold of 53.34 ms. At 100 users,
inbox and profile had the largest route-level read p99 increases.
Thread reads and unread counts also contributed to the additional reads
above 43.07 ms. Replies and bookmarks accounted for most of the additional
writes above 69.84 ms. The 100-user p99 increases held across all three
trials. Server CPU per completed HTTP request rose from 1.97 to 2.23 ms
at that level, including the CPU spent on background work.

The latest feed now computes conversation activity in a full pass over
the node seq, and field lookups on seqs order matching members by their
tags. The feed, thread, unread and inbox paths all use these changes.
The broad 100-user tail increases, including on profile and bookmark,
are consistent with higher shared server cost on one core. These trials
measure the two commits together and give route timing for the combined cost.

| Users | Operation | Req/s | p50 (ms) | p99 (ms) |
| ---: | --- | --- | --- | --- |
| 1 | Latest threads | 24.65 → 23.00 (-6.7%) | 11.76 → 13.06 (+11.1%) | 23.11 → 23.58 (+2.0%) |
| 1 | Open a thread | 33.05 → 30.66 (-7.2%) | 1.49 → 1.62 (+8.6%) | 17.86 → 17.51 (-2.0%) |
| 1 | Thread unread count | 24.72 → 23.06 (-6.7%) | 0.87 → 0.95 (+8.5%) | 12.13 → 13.08 (+7.8%) |
| 1 | Notification inbox | 24.79 → 23.00 (-7.2%) | 1.73 → 1.87 (+8.0%) | 16.88 → 18.08 (+7.1%) |
| 1 | Own profile | 24.72 → 23.06 (-6.7%) | 0.93 → 1.00 (+7.2%) | 15.86 → 15.60 (-1.7%) |
| 1 | Reply | 16.52 → 15.40 (-6.8%) | 9.39 → 9.84 (+4.8%) | 25.99 → 25.45 (-2.1%) |
| 1 | Reaction | 8.26 → 7.73 (-6.4%) | 9.01 → 9.72 (+7.9%) | 20.39 → 22.33 (+9.5%) |
| 1 | Bookmark | 8.26 → 7.73 (-6.4%) | 11.33 → 12.02 (+6.1%) | 30.02 → 27.87 (-7.2%) |
| 10 | Latest threads | 60.12 → 59.94 (-0.3%) | 15.68 → 15.66 (-0.1%) | 33.88 → 32.44 (-4.3%) |
| 10 | Open a thread | 80.50 → 80.45 (-0.1%) | 14.43 → 14.57 (+1.0%) | 36.30 → 34.59 (-4.7%) |
| 10 | Thread unread count | 60.32 → 60.01 (-0.5%) | 14.20 → 13.85 (-2.4%) | 36.06 → 37.26 (+3.3%) |
| 10 | Notification inbox | 60.39 → 60.07 (-0.5%) | 14.72 → 14.71 (0.0%) | 44.31 → 36.26 (-18.2%) |
| 10 | Own profile | 60.52 → 60.21 (-0.5%) | 14.24 → 13.81 (-3.0%) | 37.48 → 34.11 (-9.0%) |
| 10 | Reply | 40.35 → 40.23 (-0.3%) | 21.21 → 21.50 (+1.3%) | 58.32 → 58.89 (+1.0%) |
| 10 | Reaction | 20.17 → 20.11 (-0.3%) | 20.01 → 18.95 (-5.3%) | 48.98 → 56.69 (+15.7%) |
| 10 | Bookmark | 20.11 → 20.05 (-0.3%) | 19.32 → 19.22 (-0.5%) | 55.10 → 59.42 (+7.9%) |
| 50 | Latest threads | 60.74 → 58.14 (-4.3%) | 15.37 → 15.91 (+3.5%) | 35.41 → 36.24 (+2.3%) |
| 50 | Open a thread | 82.65 → 78.46 (-5.1%) | 14.04 → 14.95 (+6.5%) | 38.99 → 39.76 (+2.0%) |
| 50 | Thread unread count | 62.14 → 58.74 (-5.5%) | 13.65 → 14.48 (+6.1%) | 37.84 → 42.29 (+11.8%) |
| 50 | Notification inbox | 61.74 → 59.34 (-3.9%) | 14.58 → 14.72 (+1.0%) | 41.69 → 39.70 (-4.8%) |
| 50 | Own profile | 62.47 → 59.21 (-5.2%) | 14.38 → 14.65 (+1.8%) | 38.96 → 38.71 (-0.6%) |
| 50 | Reply | 41.02 → 39.36 (-4.1%) | 21.07 → 21.48 (+1.9%) | 64.79 → 60.53 (-6.6%) |
| 50 | Reaction | 20.58 → 19.71 (-4.2%) | 18.69 → 20.08 (+7.4%) | 45.98 → 68.69 (+49.4%) |
| 50 | Bookmark | 20.65 → 19.65 (-4.8%) | 20.23 → 19.55 (-3.3%) | 46.97 → 51.08 (+8.8%) |
| 100 | Latest threads | 61.27 → 57.77 (-5.7%) | 14.82 → 16.19 (+9.2%) | 34.00 → 32.95 (-3.1%) |
| 100 | Open a thread | 87.58 → 80.53 (-8.0%) | 14.46 → 15.46 (+6.9%) | 50.03 → 52.80 (+5.5%) |
| 100 | Thread unread count | 66.13 → 60.17 (-9.0%) | 14.02 → 14.74 (+5.1%) | 48.62 → 51.14 (+5.2%) |
| 100 | Notification inbox | 65.80 → 60.23 (-8.5%) | 14.47 → 15.91 (+10.0%) | 43.07 → 52.78 (+22.6%) |
| 100 | Own profile | 65.00 → 59.70 (-8.2%) | 13.56 → 14.63 (+8.0%) | 39.64 → 52.70 (+32.9%) |
| 100 | Reply | 44.02 → 39.73 (-9.7%) | 21.52 → 22.13 (+2.9%) | 72.03 → 87.72 (+21.8%) |
| 100 | Reaction | 22.04 → 19.90 (-9.7%) | 19.70 → 20.18 (+2.4%) | 81.74 → 86.00 (+5.2%) |
| 100 | Bookmark | 21.84 → 19.77 (-9.5%) | 20.49 → 19.77 (-3.5%) | 66.96 → 83.09 (+24.1%) |

### Journal frames by request

Mean frame sizes pool the measured windows across all four levels and
three trials per build.

| Request | v5 frames | v6 frames | Mean bytes v5 → v6 |
| --- | ---: | ---: | ---: |
| `replyToThread` | 6,385 | 6,121 | 4,663.58 → 5,168.22 |
| `addReaction` | 3,119 | 2,993 | 326.09 → 414.08 |
| `removeReaction` | 82 | 71 | 165.00 → 253.00 |
| `saveBookmark` | 3,112 | 2,973 | 310.09 → 310.08 |
| `unsaveBookmark` | 84 | 79 | 170.00 → 170.00 |
| `claimMail` | 15,843 | 15,114 | 1,082.11 → 1,082.06 |
| `mailSent` | 15,844 | 15,133 | 1,070.11 → 1,070.05 |

The extra journal bytes per reply and reaction come from recording seq
membership edits. Replies append posts, registrations, notifications and
mail messages to the converted seqs, in addition to the existing node
append. Reaction adds and removals now record their own order edits, adding
88 bytes per frame. Bookmark and mail-delivery frame sizes were essentially
flat. At 10 users, reply frames accounted for most of the increase in
bytes/s. At 100 users, a lower reply rate and fewer background mail commits
offset the larger reply and reaction frames.

### Raw data

The gzip summaries include the timestamp, sequence,
request and size of each measured journal frame, and use the format versions
read from the journal headers in place of the launcher's hard-coded format
label.

- Rust v5 · 1 core. [Run 1](seq-order-before-1-rust.json.gz) · [Run 2](seq-order-before-2-rust.json.gz) · [Run 3](seq-order-before-3-rust.json.gz)
- Rust v6 · 1 core. [Run 1](seq-order-after-1-rust.json.gz) · [Run 2](seq-order-after-2-rust.json.gz) · [Run 3](seq-order-after-3-rust.json.gz)

## 2026-12-11 · Sequence lookup and append speed

In the initial three-trial comparison, the optimized format-6 build
completed **5.0%, 8.1%, and 8.6% more
requests/s** than format 5 at 1, 10, and 100 users. It completed **10.1%
fewer at 50 users**, where read and write p99 were 16.0% and 8.0% higher.
Write p99 also missed the 5% target at 100 users, by rising 7.1%.
The five-pair recheck below puts the 50-user throughput gap within
observed run-to-run variation.

### Conditions

The one-core comparison used the prebuilt `9129200a` release (format 5)
and the optimized release based on `969ef3a6` (format 6). Both ran on the
same 16-vCPU Xeon E5-2699 v4 VM with ext4 on `/dev/vdb`, Rust 1.100.1
and Bun 1.4.0. The server used CPU 0 and the client used CPUs 4–7. Each
format's seed had the same logical inventory. Each level copied its
format's stopped seed, warmed up for 5 s, and admitted requests for
15 s with one latest-feed request in flight. The build order alternated
within the three trial pairs. All six trials passed the reserved-core
idle check after three attempts were stopped at preflight. No builds or
tests ran during measurement. Activity on CPUs 0–7 outside the sampled
server and client ranged from 0.05 to 0.27 cores in the accepted windows.

### Throughput, latency, journal growth and CPU

Cells show format 5 → optimized format 6. Each value is the median of
three trial statistics at that level. Throughput includes in-flight
drain. Read and write percentiles are grouped within each trial. Journal
growth counts bytes of frames timestamped in the measurement window,
including 28-byte frame prefixes and background mail commits. MB is
decimal. Server CPU includes background work.

| Users | Req/s | Read p50 (ms) | Read p99 (ms) | Write p50 (ms) | Write p99 (ms) | Journal (MB/s) | Server CPU (ms/req) |
| ---: | --- | --- | --- | --- | --- | --- | --- |
| 1 | 157.25 → 165.12 (+5.0%) | 1.56 → 1.42 (-9.0%) | 18.25 → 17.75 (-2.7%) | 9.91 → 9.68 (-2.2%) | 29.89 → 30.46 (+1.9%) | 0.166 → 0.183 (+9.9%) | 2.545 → 2.342 (-8.0%) |
| 10 | 405.89 → 438.59 (+8.1%) | 14.72 → 13.74 (-6.7%) | 34.30 → 33.18 (-3.2%) | 20.09 → 19.17 (-4.6%) | 47.81 → 48.07 (+0.5%) | 0.408 → 0.463 (+13.5%) | 2.109 → 1.950 (-7.5%) |
| 50 | 431.24 → 387.48 (-10.1%) | 14.08 → 14.87 (+5.6%) | 38.93 → 45.15 (+16.0%) | 19.51 → 22.45 (+15.1%) | 66.47 → 71.76 (+8.0%) | 0.452 → 0.431 (-4.7%) | 2.022 → 2.121 (+4.9%) |
| 100 | 408.05 → 443.05 (+8.6%) | 15.35 → 14.29 (-6.9%) | 52.78 → 46.95 (-11.1%) | 21.88 → 21.77 (-0.5%) | 84.96 → 90.96 (+7.1%) | 0.418 → 0.477 (+14.3%) | 2.109 → 1.898 (-10.0%) |

At one user, latest-feed p50 fell from 12.05 to 11.06 ms. At 50 users,
the optimized build used 4.9% more server CPU per request
and occupied a slightly smaller share of its core (median 82.1% versus
84.2%). Its three rates ranged from 365.6 to 401.3 requests/s, and the
baseline ranged from 394.8 to 431.8. Inbox and bookmark had the largest
route-level p99 increases in milliseconds at this level. At 100 users,
reply p99 went from 77.87 to 100.63 ms even as total server CPU per
request fell 10.0%.

In a separate 50-user diagnostic, `strace` measured successful
`fdatasync` calls on the journal descriptor for a 12 s window in each
build. The writer spent 44.1% and 37.7% of the traced windows syncing
for format 5 and optimized format 6, respectively. Sync p99 was 46.0
and 23.1 ms. Both traced runs completed about 287 requests/s, below the
untraced mixed trials. Sync is a substantial source of write latency.
The traced pair leaves the optimized build's 50-user throughput gap and
the remaining write tails in the untraced trials unresolved.

### Profile before the change

The diagnostic compared `9129200a` with the unmodified format-6 build at
`969ef3a6`. Each case drove one route at a time at 1 and 100 users, with
2 s of warm-up and 10 s of request admission. All users could dispatch a
feed request in the feed-only case. The server used CPU 0, the Bun client
used CPUs 4–7, and the sampler used CPU 3. Each case loaded a fresh copy
of its format's seed.

This host blocked `perf`. A separate process used `ptrace` and libunwind
to take native stacks from runnable server threads at jittered intervals.
The CPU column uses server process accounting divided by completed HTTP
requests, including background work. Stack shares give approximate
attribution. Inlining and stops around syscalls limit their precision.

| Operation | Users | Server CPU per request, v5 → unmodified v6 (ms) | Stacks sampled, v5 → v6 |
| --- | ---: | ---: | ---: |
| Latest threads | 1 | 7.013 → 7.497 | 1,331 → 1,331 |
| Latest threads | 100 | 5.411 → 5.413 | 2,027 → 2,008 |
| Notification inbox | 1 | 0.543 → 0.578 | 1,141 → 1,181 |
| Notification inbox | 100 | 0.272 → 0.330 | 2,237 → 2,279 |
| Reply | 1 | 5.031 → 6.094 | 674 → 703 |
| Reply | 100 | 1.407 → 1.793 | 1,286 → 1,215 |

On format 6, sequence lookups appeared on 6.9% and 6.1% of feed stacks at
1 and 100 users. They were strongest in the path that collects members
from an identity-ordered relation. The format-6 feed also makes a full pass
over nodes to compute activity. Identity encoding appeared on 14–21% of
feed stacks across the two builds, with much of that work under formatting
and string growth.

Sequence lookup accounted for 0.4% and 1.5% of format-6 inbox stacks.
Allocator, HTTP and scheduling frames accounted for much of the remaining
activity. Sequence lookup appeared on 2.8% of the 100-user reply stacks.
Append and commit membership checks each accounted for less than 1% of
reply stacks. Journal frame encoding including CRC rose from 1.8% to 2.8%
of the 100-user reply stacks. At one user, `fdatasync` appeared on about
32% of reply stacks in each build, including calls from the background mail
driver. The samples support the lookup and allocation changes and give
only coarse attribution for the additional cost of the write workloads.

### Engine changes

Live order tags use the same paged identity index as rows, including the
sparse fallback for large identity gaps. A membership lookup can stream
identity-ordered matches when the sequence agrees with identity order.
Lookups that collect their matches check tag order before sorting. The
engine saves and restores the identity-order state at savepoints.
Appends use the last tag directly and use the existing tag relabeling when
space runs out. Identity encoding reserves space for the complete wire
name before writing. The journal encodes the same format-6 order edits and
commit validation still checks membership.

### Five-pair recheck at 50 and 100 users

The recheck reused the same release binaries, stopped seeds and one-core
configuration. It ran 50 and then 100 users on each trial, alternating
format 5 and optimized format 6 for five trials per build. Each level
used a 5 s warm-up, 15 s of request admission and one latest feed in
flight. The process check and reserved-core preflight ran before every
attempt. Seven attempts stopped at preflight for busy cores. One more
trial was discarded after five socket closures at 50 users. All ten
accepted trials had zero request errors. During measurement, activity on
CPUs 0–7 outside the sampled server and client ranged from 0.05 to 0.41
cores.

Each cell shows the median and the trial minimum–maximum in parentheses.
Throughput includes in-flight drain. Server CPU is process CPU time per
completed request, including background work.

| Users | Build | Req/s | Read p99 (ms) | Write p99 (ms) | Server CPU (ms/req) |
| ---: | --- | --- | --- | --- | --- |
| 50 | Before | 423.99 (408.63–472.84) | 34.52 (32.54–35.31) | 48.49 (43.28–50.37) | 1.977 (1.794–2.091) |
| 50 | After | 435.73 (410.68–442.96) | 35.15 (32.10–39.25) | 48.34 (47.01–75.55) | 1.971 (1.896–2.010) |
| 100 | Before | 428.59 (410.67–440.28) | 47.65 (37.91–68.04) | 75.27 (59.27–93.48) | 2.013 (1.916–2.084) |
| 100 | After | 401.24 (396.57–478.95) | 42.59 (32.98–46.55) | 62.11 (58.52–71.31) | 2.000 (1.807–2.127) |

At 50 users the throughput gap was within the observed run-to-run
variation. The optimized median was 2.8% higher and CPU per request was
nearly equal. The paired throughput changes ranged from −7.85% to +5.38%,
with the optimized build ahead in two of the five pairs. Read and write
p99 medians differed by +1.8% and −0.3%, respectively. Two optimized
trials had higher write p99s of 65.95 and 75.55 ms.

At 100 users the optimized median throughput was 6.4% lower. The trial
ranges overlapped, with paired changes from −9.9% to +16.6%. Read and
write p99 medians fell 10.6% and 17.5%, respectively, and CPU per request
was nearly equal. The two sessions show opposite directions for median
100-user throughput.

### Raw data

The gzip summaries include individual request samples and the timestamp,
sequence, request name and size of measured journal frames. Store format
versions were verified against the journal headers.

- Rust v5 · 1 core. [Run 1](seq-speed-before-1-rust.json.gz) · [Run 2](seq-speed-before-2-rust.json.gz) · [Run 3](seq-speed-before-3-rust.json.gz)
- Optimized Rust v6 · 1 core. [Run 1](seq-speed-after-1-rust.json.gz) · [Run 2](seq-speed-after-2-rust.json.gz) · [Run 3](seq-speed-after-3-rust.json.gz)
- Rust v5 · 50/100-user recheck. [Run 1](seq-speed-repeat-before-1-rust.json.gz) · [Run 2](seq-speed-repeat-before-2-rust.json.gz) · [Run 3](seq-speed-repeat-before-3-rust.json.gz) · [Run 4](seq-speed-repeat-before-4-rust.json.gz) · [Run 5](seq-speed-repeat-before-5-rust.json.gz)
- Optimized Rust v6 · 50/100-user recheck. [Run 1](seq-speed-repeat-after-1-rust.json.gz) · [Run 2](seq-speed-repeat-after-2-rust.json.gz) · [Run 3](seq-speed-repeat-after-3-rust.json.gz) · [Run 4](seq-speed-repeat-after-4-rust.json.gz) · [Run 5](seq-speed-repeat-after-5-rust.json.gz)

## 2026-12-11 · Feed and inbox paging

This rerun uses composition filters and early exit in generated views.
The concept queries supply candidates in order. The views stop evaluating
cases once they have enough rows.

Both modes ran the same Rust release binary on CPU 0 of an Intel Xeon
E5-2699 v4 host, with the Bun client on CPUs 4–7 and the format-6 file
journal on ext4. Each trial reused the original stopped seed with 100
threads and 3,000 replies. The mixed workload ran at 1 and 100 clients
with 5 s of warm-up, 15 s of request admission, and at most one latest
feed request in flight. Paged requests sent `limit: 20` for the first
page of `/threads/latest` and `/notifications/inbox`.

Three trials per mode passed the reserved-core idle check and completed
with zero warm-up or measurement errors. The idle check rejected 11
attempts before measurement. A trial was also excluded if activity outside
the server and client averaged at least one core during either measured
level. That excluded 1 trial. In the accepted trials, the busiest
reserved core was at 2.50–4.10% before launch. During measurement,
CPU activity outside the measured server and client ranged from
0.20 to 0.50 cores across CPUs 0–7.

Cells show the median of three trials with the trial minimum–maximum in
parentheses. Latency includes response decoding and excludes any wait
for the feed slot. Throughput includes in-flight drain.

| Clients | Route | Mode | Req/s | p50 (ms) | p99 (ms) |
| ---: | --- | --- | ---: | ---: | ---: |
| 1 | Latest | Unpaged | 24.19 (24.06–25.66) | 11.43 (11.40–11.66) | 20.21 (20.11–23.57) |
| 1 | Latest | Paged | 29.40 (28.17–29.73) | 3.58 (3.56–3.76) | 15.55 (15.28–18.19) |
| 1 | Inbox | Unpaged | 24.26 (24.06–25.79) | 1.59 (1.55–1.86) | 14.40 (14.00–16.54) |
| 1 | Inbox | Paged | 29.47 (28.17–29.80) | 1.40 (1.40–1.50) | 13.12 (12.49–17.92) |
| 100 | Latest | Unpaged | 63.56 (60.77–67.10) | 14.66 (13.82–15.40) | 32.45 (31.63–34.49) |
| 100 | Latest | Paged | 76.00 (72.16–76.14) | 11.61 (11.28–11.99) | 33.16 (30.23–35.73) |
| 100 | Inbox | Unpaged | 67.49 (65.10–70.03) | 14.50 (13.63–15.29) | 42.68 (32.51–48.56) |
| 100 | Inbox | Paged | 77.26 (74.49–77.88) | 12.14 (11.61–12.37) | 47.61 (39.10–49.29) |

| Clients | Unpaged mixed req/s | Paged mixed req/s |
| ---: | ---: | ---: |
| 1 | 161.69 (160.46–171.68) | 196.46 (188.15–198.44) |
| 100 | 446.99 (428.92–465.56) | 516.74 (496.80–517.95) |

Latest feed responses went from 100 rows to 20. Median mixed throughput
increased by 21.5% at one client and 15.6% at 100 clients.
The single-client inbox went from 21 rows to 20. At 100 clients it
averaged 41.45 rows unpaged and reached 318 rows. Paged inboxes
returned 20 rows at 100 clients.

### Raw data

- Unpaged. [Trial 1](paging-unpaged-1-rust.json.gz) · [Trial 2](paging-unpaged-2-rust.json.gz) · [Trial 3](paging-unpaged-3-rust.json.gz)
- Paged. [Trial 1](paging-paged-1-rust.json.gz) · [Trial 2](paging-paged-2-rust.json.gz) · [Trial 3](paging-paged-3-rust.json.gz)
