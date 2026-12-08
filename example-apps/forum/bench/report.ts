import { type idleCheck } from "./cpu.ts";
import { type measure, percentiles } from "./measure.ts";

const [label, portSourceLabel, ...extra] = Bun.argv.slice(2);
if (!label || extra.length) throw new Error("usage: bun report.ts LABEL [PORT_SOURCE_LABEL]");

const files = [
  { file: `${label}-rust`, name: "Rust · 1 core", affinity: "0" },
  { file: `${label}-commons-single`, name: portSourceLabel ? "Commons main · 1 core" : "Commons · 1 core", affinity: "0" },
  ...(portSourceLabel ? [{ file: `${portSourceLabel}-commons-single`, name: "Commons port source · 1 core", affinity: "0" }] : []),
  { file: `${label}-commons-multi`, name: portSourceLabel ? "Commons main · 4 cores" : "Commons · 4 cores", affinity: "0-3" },
  ...(portSourceLabel ? [{ file: `${portSourceLabel}-commons-multi`, name: "Commons port source · 4 cores", affinity: "0-3" }] : []),
];
const names = files.map(({ name }) => name);

type Phase = Awaited<ReturnType<typeof measure>>;
type Level = {
  concurrency: number;
  httpReadyMs: number;
  stackReadyMs: number;
  login: { latenciesMs: number[] };
  measurement: Phase;
  diskAfter: { allocatedBytes: number; apparentBytes: number };
};
type Run = {
  configuration: string;
  startedAt: string;
  valid: boolean;
  error: string;
  affinity: { client: string; servers: string };
  initialIdleCheck: Awaited<ReturnType<typeof idleCheck>>;
  finalLoadAverage: number[];
  workload: { warmSeconds: number; seconds: number; feedInFlightLimit: number | null };
  baseline: { inventory: unknown; disk: Level["diskAfter"] };
  levels: Level[];
};

const runs: Run[] = await Promise.all(files.map(async (entry) => {
  const json = new URL(`./${entry.file}.json`, import.meta.url);
  if (await Bun.file(json).exists()) return Bun.file(json).json();
  entry.file += ".json.gz";
  const compressed = await Bun.file(new URL(`./${entry.file}`, import.meta.url)).arrayBuffer();
  return JSON.parse(new TextDecoder().decode(Bun.gunzipSync(new Uint8Array(compressed))));
}));
const [rust] = runs;
for (const [i, run] of runs.entries()) {
  if (run.affinity.client !== "4-7" || run.affinity.servers !== files[i].affinity) {
    throw new Error(`${run.configuration} used the wrong CPU allocation`);
  }
  if (!run.valid) throw new Error(`${run.configuration} is invalid: ${run.error}`);
  if (
    JSON.stringify(run.workload) !== JSON.stringify(rust.workload) ||
    JSON.stringify(run.baseline.inventory) !== JSON.stringify(rust.baseline.inventory)
  ) throw new Error("workloads or baseline inventories differ");
}

const n = (value: number) => value.toFixed(2);
const mib = (bytes: number) => n(bytes / 1024 ** 2);
const latency = (value: { p50: number | null; p95: number | null; p99: number | null }) =>
  [value.p50, value.p95, value.p99].map((v) => v === null ? "—" : n(v)).join(" / ");
const operations = {
  latest: "Latest threads",
  thread: "Open thread",
  unread: "Thread unread count",
  inbox: "Notification inbox",
  profile: "Own profile",
  reply: "Reply",
  reaction: "Reaction",
  bookmark: "Bookmark",
} as const;
function totals(level: Level) {
  const { results, elapsedMs } = level.measurement;
  const count = Object.values(results).reduce((total, kind) => total + kind.successes, 0);
  const writes = results.reply.successes + results.reaction.successes + results.bookmark.successes;
  return { rps: count / (elapsedMs / 1000), writes: 100 * writes / count };
}

console.log(`# Forum HTTP benchmark

The Rust forum runs flows one at a time on one writer thread and serves
HTTP and JSON with a separate asynchronous I/O thread. Both processes in the
single-core Commons configuration shared CPU 0, the same CPU assigned to
Rust in its run. Four-core Commons could use any of CPUs 0–3. The Bun load
generator used CPUs 4–7 throughout.

The single-core results use the same CPU budget.
Each level used a ${rust.workload.warmSeconds} s warm-up and admitted new requests
for ${rust.workload.seconds} s before draining in-flight requests. Throughput includes
the drain. All HTTP population, sign-in, warm-up, and measured calls succeeded.
${rust.workload.feedInFlightLimit === 1 ? `
Every configuration admitted at most one latest-feed HTTP request at a time.
A virtual user waiting for that slot paused its cycle. Any intent still
waiting at the end of the window went unsent. HTTP latency starts at
dispatch. Feed admission wait and unsent counts are reported below.
` : ""}
## Throughput

Rates are completed HTTP requests per second. The next table shows the
percentage of completed requests that were writes.

| VUs | ${names.join(" | ")} |
| ---: | ${names.map(() => "---:").join(" | ")} |`);
for (const [i, level] of rust.levels.entries()) {
  console.log(`| ${level.concurrency} | ${runs.map((run) => n(totals(run.levels[i]).rps)).join(" | ")} |`);
}

console.log(`
| VUs | ${names.join(" | ")} |
| ---: | ${names.map(() => "---:").join(" | ")} |`);
for (const [i, level] of rust.levels.entries()) {
  console.log(`| ${level.concurrency} | ${runs.map((run) => n(totals(run.levels[i]).writes) + "%").join(" | ")} |`);
}

console.log(`
## Per operation

Each cell gives successful requests per second, then p50 / p95 / p99 latency
in milliseconds, then sample count. Latency includes downloading and decoding
the JSON body. The 1-VU rows give sequential single-request latency in the
same mix. Every per-operation error count is zero. With small sample counts,
p95 and p99 often both equal the largest observed latency.

| VUs | Operation | ${names.join(" | ")} |
| ---: | --- | ${names.map(() => "---").join(" | ")} |`);
for (const [i, level] of rust.levels.entries()) {
  for (const [key, name] of Object.entries(operations) as [keyof typeof operations, string][]) {
    const cells = runs.map((run) => {
      const row = run.levels[i].measurement.results[key];
      return `${n(row.requestsPerSecond)} · ${latency(row)} · n=${row.successes}`;
    });
    console.log(`| ${level.concurrency} | ${name} | ${cells.join(" | ")} |`);
  }
}

if (rust.workload.feedInFlightLimit === 1) {
  console.log(`
## Feed admission

Each cell gives p50 wait before dispatch in milliseconds and the number of
unsent latest-feed intents at the end of the measured window.

| VUs | ${names.join(" | ")} |
| ---: | ${names.map(() => "---").join(" | ")} |`);
  for (const [i, level] of rust.levels.entries()) {
    const cells = runs.map((run) => {
      const { feedWaitMs, unsentFeedIntents } = run.levels[i].measurement;
      return `${n(percentiles(feedWaitMs).p50 ?? 0)} ms · ${unsentFeedIntents} unsent`;
    });
    console.log(`| ${level.concurrency} | ${cells.join(" | ")} |`);
  }
}

console.log(`
## CPU, memory, and startup

Observed CPU is the average number of logical CPUs used during each mixed
interval. RSS is the highest simultaneous sum sampled every 500 ms and can include
shared pages in multiple processes. Startup
runs from process launch to HTTP readiness with seeded data. For Commons,
stack readiness includes starting MongoDB and HTTP readiness measures the
Bun launch after MongoDB is listening.

| Configuration | VUs | Rust CPU cores | Bun CPU cores | mongod CPU cores | Other activity on CPUs 0–7 | Peak RSS MiB | HTTP ready ms | Stack ready ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |`);
for (const [i, run] of runs.entries()) {
  for (const level of run.levels) {
    const { measurement } = level;
    const cpu = (name: string) => {
      const process = measurement.processTotals.find((process) => process.name === name);
      return process ? n(process.cpuPercentOfOneCore / 100) : "—";
    };
    console.log(`| ${names[i]} | ${level.concurrency} | ${cpu("serve")} | ${cpu("bun")} | ${cpu("mongod")} | ${n(measurement.unassignedCpuCores)} | ${mib(measurement.peakCombinedRssKiB * 1024)} | ${n(level.httpReadyMs)} | ${n(level.stackReadyMs)} |`);
  }
}

console.log(`
The other-activity estimates subtract server and client process CPU from
aggregate busy time on CPUs 0–7. They include kernel work outside those
processes and accounting noise. The idle check samples the reserved CPUs for
two seconds before launch. A run is marked idle when every reserved CPU was
at most 5% busy during that sample. Load average covers all 16 CPUs, including
the CPUs assigned to other workers.

| Configuration | Reserved CPUs idle before launch | Busiest reserved CPU before launch | Load average before, 1 / 5 / 15 min | Load average after, 1 / 5 / 15 min |
| --- | --- | ---: | --- | --- |`);
for (const [i, run] of runs.entries()) {
  const idle = run.initialIdleCheck;
  const busiest = Math.max(...idle.usage.map((core) => core.busyPercent));
  console.log(`| ${names[i]} | ${idle.quiet ? "Yes" : "No"} | ${n(busiest)}% | ${idle.loadAverage.map(n).join(" / ")} | ${run.finalLoadAverage.map(n).join(" / ")} |`);
}

console.log(`
## Sign-in and disk

Each virtual user signed in once before warming up at its concurrency level.
Sign-ins were sequential and are pooled across levels. The measurement
includes password verification and creation of a fresh session.

| Configuration | Logins | Sign-in p50 / p95 / p99 ms | Errors | Baseline allocated MiB | Baseline apparent MiB | Allocated MiB after 100 VUs |
| --- | ---: | --- | ---: | ---: | ---: | ---: |`);
for (const [i, run] of runs.entries()) {
  const login = run.levels.flatMap((level) => level.login.latenciesMs);
  const last = run.levels.at(-1)!;
  console.log(`| ${names[i]} | ${login.length} | ${latency(percentiles(login))} | 0 | ${mib(run.baseline.disk.allocatedBytes)} | ${mib(run.baseline.disk.apparentBytes)} | ${mib(last.diskAfter.allocatedBytes)} |`);
}

console.log("\nRaw results and run start times.\n");
for (const [i, run] of runs.entries()) {
  const file = files[i].file;
  console.log(`- ${names[i]}, ${run.startedAt}. [Raw JSON](${file.endsWith(".json.gz") ? file : file + ".json"})`);
}
