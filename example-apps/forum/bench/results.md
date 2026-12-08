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
