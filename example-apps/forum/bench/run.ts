import { existsSync, readFileSync, mkdirSync } from "node:fs";
import { homedir, loadavg, release, totalmem } from "node:os";
import { resolve, join } from "node:path";
import { Api, type Side } from "./api.ts";
import { profileFeed } from "./profile-feed.ts";
import { syncTrace } from "./sync-trace.ts";
import { idleCheck } from "./cpu.ts";
import { accounts } from "./accounts.ts";
import { concurrencies, kinds, measure, percentiles, signIn } from "./measure.ts";
import { type Dataset, populate, seed } from "./populate.ts";

const scratch = process.env.BENCH_SCRATCH ?? "/mnt/dev-temporary/sync-engine/scratch/bench";
const repo = resolve(import.meta.dir, "../../..");
const commonsMain = process.env.BENCH_COMMONS_MAIN === "1";
const commons = join(scratch, commonsMain ? "commons-main" : "commons");
const commonsSource = commonsMain ? commons : join(homedir(), "Dev/commons");
const mongod = join(homedir(), ".cache/mongodb-binaries/mongod-x64-ubuntu-8.2.6");
const cargo = join(homedir(), ".cargo/bin/cargo");
const target = process.env.CARGO_TARGET_DIR!;
const rustServer = join(target, "release/serve");
const [configuration, label, baselineArg, ...extra] = Bun.argv.slice(2);
if ((configuration !== "commons-single" && configuration !== "commons-multi" && configuration !== "rust") || !/^[a-zA-Z0-9][a-zA-Z0-9-]*$/.test(label ?? "") || extra.length) {
  throw new Error("usage: ./run.sh rust|commons-single|commons-multi LABEL [BASELINE_PATH]");
}
const side: Side = configuration === "rust" ? "rust" : "commons";
const serverCpus = configuration === "commons-multi" ? "0-3" : "0";
const clientCpus = "4-7";
const diagnostic = process.env.BENCH_DIAGNOSTIC;
const diagnostics = side === "commons" ? ["feed-profile"] : ["sync-trace", "no-sync", "sync-control"];
const paging = process.env.BENCH_PAGING;
if (paging !== undefined &&
    (side !== "rust" || diagnostic || (paging !== "paged" && paging !== "unpaged"))) {
  throw new Error("BENCH_PAGING must be paged or unpaged and requires a regular Rust run");
}
const pageLimit = paging === "paged" ? 20 : paging ? null : undefined;
const levelsToRun = paging ? [1, 100] : diagnostic === "feed-profile" ? [1] : diagnostic ? [100] : concurrencies;
if (diagnostic && (!baselineArg || !diagnostics.includes(diagnostic))) {
  throw new Error("diagnostics require an existing seed and a matching server configuration");
}
if (baselineArg && !/^[a-zA-Z0-9][a-zA-Z0-9-]*(?:\/[a-zA-Z0-9][a-zA-Z0-9-]*)*$/.test(baselineArg)) {
  throw new Error("baseline must name a directory in benchmark scratch");
}
const root = join(scratch, label + "-" + configuration);
mkdirSync(root);
const baseline = baselineArg ? join(scratch, baselineArg) : join(root, "baseline");
const origin = "http://127.0.0.1:37180";
const dbPort = 37182;
const dataName = side === "commons" ? "mongo" : "store";
const api = new Api(side, origin, side === "commons" && commonsMain);
const seconds = Number(process.env.BENCH_SECONDS ?? "30");
const warmSeconds = Number(process.env.BENCH_WARMUP_SECONDS ?? "8");
const serialFeed = process.env.BENCH_SERIAL_FEED === "1";
if (!(Number.isFinite(seconds) && Number.isFinite(warmSeconds) && seconds > 0 && warmSeconds > 0)) {
  throw new Error("benchmark duration and warm-up must be finite positive seconds");
}

function command(args: string[], cwd = repo, stdin?: Buffer) {
  const proc = Bun.spawnSync(args, { cwd, stdin, stderr: "inherit" });
  if (proc.exitCode !== 0) throw new Error(`${args.join(" ")} exited ${proc.exitCode}`);
  return proc.stdout.toString();
}

function disk(directory: string) {
  const bytes = (option: string[]) =>
    Number(command(["du", "-s", "-B1", ...option, directory]).split(/\s/)[0]);
  return { allocatedBytes: bytes([]), apparentBytes: bytes(["--apparent-size"]) };
}

const databaseUri = `mongodb://127.0.0.1:${dbPort}/forumbench`;
const commonsEnv = {
  PATH: process.env.PATH,
  TMPDIR: process.env.TMPDIR,
  MONGODB_URI: databaseUri + (diagnostic === "feed-profile" ? "?appName=forum-bench-http" : ""),
  ...(diagnostic === "feed-profile" ? { SLOW_REQUEST_MS: "1" } : {}),
  PUBLIC_ORIGIN: origin,
  INVITATION_SECRET: "forum-benchmark-local-setting-only",
  VOUCHER_SECRET: "forum-benchmark-local-voucher-setting-only",
  NODE_ENV: "production",
  HOST: "127.0.0.1",
  PORT: "37180",
  LOG_LEVEL: "error",
};

const children = new Map<ReturnType<typeof Bun.spawn>, string>();
function spawn(args: string[], directory: string, log: string, env?: Record<string, string | undefined>) {
  const proc = Bun.spawn(["taskset", "-c", serverCpus, ...args], {
    cwd: directory, env, stdin: "ignore", stdout: Bun.file(log), stderr: Bun.file(log + ".stderr"),
  });
  children.set(proc, args[0]);
  return proc;
}

async function stop() {
  // The HTTP process exits before its database.
  for (const [proc, name] of [...children].reverse()) {
    if (proc.exitCode === null) proc.kill("SIGTERM");
    const kill = setTimeout(() => proc.kill("SIGKILL"), 20_000);
    const code = await proc.exited;
    clearTimeout(kill);
    children.delete(proc);
    if (code !== 0) console.error(`process ${name} exited with status ${code}`);
  }
}

for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.once(signal, () => { void stop().then(() => process.exit(1)); });
}

async function ready(probe: () => Promise<boolean>, proc: ReturnType<typeof Bun.spawn>) {
  const deadline = performance.now() + 90_000;
  while (performance.now() < deadline && proc.exitCode === null) {
    if (await probe().catch(() => false)) return;
    await Bun.sleep(10);
  }
  throw new Error("readiness failed; see child logs in " + root);
}

async function startMongo(directory: string) {
  const log = join(directory, "mongod.log");
  const proc = spawn([
    mongod, "--bind_ip", "127.0.0.1", "--port", String(dbPort),
    "--dbpath", join(directory, "mongo"), "--logpath", log,
  ], directory, join(directory, "mongo-console.log"));
  await ready(async () => existsSync(log) && readFileSync(log, "utf8").includes("Waiting for connections"), proc);
  return proc;
}

async function startHttp(directory: string, mongo?: ReturnType<typeof Bun.spawn>) {
  const start = performance.now();
  const proc = side === "commons"
    ? spawn(["bun", "--no-env-file", "src/start.ts"], commons, join(directory, "server.log"), commonsEnv)
    : spawn(diagnostic === "sync-trace"
      ? ["strace", "-D", "-ff", "-ttt", "-T", "-e", "trace=fdatasync,fsync", "-o", join(directory, "sync"), rustServer]
      : [rustServer], directory, join(directory, "server.log"), {
      FORUM_BIND: "127.0.0.1:37180",
      FORUM_PUBLIC_ORIGIN: origin,
      FORUM_DATA_DIR: join(directory, "store"),
      FORUM_CREATE_STORE: "1",
      FORUM_QUEUE_SIZE: "128",
      ...(diagnostic === "no-sync" ? { LD_PRELOAD: join(root, "no-sync.so") } : {}),
    });
  await ready(async () => {
    const response = await fetch(origin + "/health/ready", {
      signal: AbortSignal.timeout(500), redirect: "error", proxy: "",
    });
    await response.arrayBuffer();
    return response.status === 200;
  }, proc);
  const processes = [{ name: side === "commons" ? "bun" : "serve", pid: proc.pid }];
  if (mongo) processes.push({ name: "mongod", pid: mongo.pid });
  const httpReadyMs = performance.now() - start;
  const checked = processes.map((process) => {
    const affinity = allowedCpus(process.pid);
    if (affinity !== serverCpus) {
      throw new Error(`${process.name} affinity ${affinity}, expected ${serverCpus}`);
    }
    return { ...process, affinity };
  });
  return { processes: checked, httpReadyMs };
}

function installCommons() {
  mkdirSync(commons, { recursive: true });
  if (!commonsMain) command([
    "rsync", "-a", "--delete", "--exclude=.git", "--exclude=node_modules",
    "--exclude=.env", "--exclude=.env.*", commonsSource + "/", commons + "/",
  ]);
  command(["bun", "--no-env-file", "install", "--frozen-lockfile"], commons);
}

function buildRust(seedNeeded: boolean) {
  command([cargo, "build", "--locked", "--release", "-p", "forum"]);
  if (!seedNeeded) return;
  const project = join(root, "seed-project");
  mkdirSync(project);
  command(["cp", join(repo, "Cargo.lock"), join(project, "Cargo.lock")]);
  const manifest = `[package]
name = "forum-bench-seed"
version = "0.1.0"
edition = "2024"

[[bin]]
name = "forum-bench-seed"
path = "${join(import.meta.dir, "seed.rs")}"

[dependencies]
forum = { path = "${join(repo, "example-apps/forum")}" }
engine = { path = "${join(repo, "crates/engine")}" }
persistence = { path = "${join(repo, "crates/persistence")}" }
`;
  return Bun.write(join(project, "Cargo.toml"), manifest).then(() => {
    command([cargo, "build", "--offline", "--release", "--manifest-path", join(project, "Cargo.toml")]);
  });
}

async function makeBaseline() {
  mkdirSync(baseline);
  const userFile = join(baseline, "users.txt");
  let mongo;
  let users: string[];
  if (side === "commons") {
    mkdirSync(join(baseline, "mongo"));
    mongo = await startMongo(baseline);
    const seedProc = spawn(
      ["bun", "--no-env-file", join(import.meta.dir, "seed-commons.ts"), commons, userFile, commonsMain ? "main" : "port-source"],
      commons, join(baseline, "accounts.log"), commonsEnv,
    );
    if (await seedProc.exited !== 0) throw new Error("Commons account seeding failed; see accounts.log");
    children.delete(seedProc);
    users = (await Bun.file(userFile).text()).trim().split("\n");
  } else {
    const input = accounts.map((a) => [a.username, a.password, a.displayName, a.email].join("\t"));
    const output = command([join(target, "release/forum-bench-seed"), join(baseline, "store")],
      repo, Buffer.from(input.join("\n") + "\n"));
    await Bun.write(userFile, output);
    users = output.trim().split("\n");
  }
  if (users.length !== accounts.length || new Set(users).size !== users.length) {
    throw new Error("expected 501 distinct user identities");
  }
  await startHttp(baseline, mongo);
  const data = await populate(api, users);
  await Bun.write(join(baseline, "dataset.json"), JSON.stringify(data));
  await stop();
}

function allowedCpus(pid: number) {
  return readFileSync(`/proc/${pid}/status`, "utf8").match(/^Cpus_allowed_list:\s*(.*)$/m)?.[1];
}

const output = join(import.meta.dir, `${label}-${configuration}.json`);
if (existsSync(output)) throw new Error("result already exists: " + output);
const result = {
  side, configuration, label, diagnostic: diagnostic ?? null,
  durable: diagnostic !== "no-sync",
  feedProfile: null as Awaited<ReturnType<typeof profileFeed>> | null,
  affinity: { client: clientCpus, servers: serverCpus },
  startedAt: new Date().toISOString(),
  finishedAt: null as string | null,
  initialIdleCheck: null as Awaited<ReturnType<typeof idleCheck>> | null,
  finalLoadAverage: null as number[] | null,
  valid: false,
  error: null as string | null,
  workload: { seed, ...(paging ? { paging, pageLimit } : {}), concurrencies: levelsToRun, seconds, warmSeconds, feedInFlightLimit: serialFeed ? 1 : null, profile: "own", loopback: origin },
  machine: {
    cpuModel: readFileSync("/proc/cpuinfo", "utf8").match(/^model name\s*:\s*(.*)$/m)?.[1],
    logicalCpus: Number(command(["nproc", "--all"]).trim()),
    clientLogicalCpus: Number(command(["nproc"]).trim()),
    ramBytes: totalmem(),
    kernel: release(),
    dataFilesystem: command(["findmnt", "-n", "-o", "SOURCE,FSTYPE", "-T", scratch]).trim(),
  },
  versions: {
    bun: Bun.version,
    node: command(["node", "--version"]).trim(),
    rustc: command([join(homedir(), ".cargo/bin/rustc"), "--version"]).trim(),
    cargo: command([cargo, "--version"]).trim(),
    rustCommit: command(["git", "rev-parse", "HEAD"]).trim(),
    ...(paging ? {} : {
      commonsCommit: command(["git", "rev-parse", "HEAD"], commonsSource).trim(),
      commonsSourceDiffSha256: new Bun.CryptoHasher("sha256")
        .update(command(["git", "diff", "HEAD", "--", "src", "generated", "package.json", "bun.lock"], commonsSource))
        .digest("hex"),
    }),
  } as Record<string, string>,
  config: side === "commons"
    ? { mode: "production", mongo: "standalone, default journaling and write concern", logLevel: "error" }
    : { profile: "release", storeFormat: 6, createStore: 1, queueSize: 128, connectionLimit: 128 },
  baseline: { label: baselineArg ?? null, inventory: null as Dataset["inventory"] | null,
    disk: null as ReturnType<typeof disk> | null },
  levels: [] as Record<string, unknown>[],
};

async function save() {
  await Bun.write(output, JSON.stringify(result) + "\n");
}

try {
  if (allowedCpus(process.pid) !== clientCpus) throw new Error(`run client through taskset -c ${clientCpus}`);
  for (const port of side === "commons" ? [37180, dbPort] : [37180]) {
    const listener = Bun.listen({ hostname: "127.0.0.1", port, socket: { data() {} } });
    listener.stop(true);
  }
  if (side === "commons") {
    if ((!baselineArg && !commonsMain) || !existsSync(join(commons, "node_modules"))) installCommons();
    result.versions.mongod = command([mongod, "--version"]).split("\n")[0];
    for (const pkg of ["@mit-sdg/sync-engine", "@mit-sdg/sync-engine-http", "mongodb"]) {
      result.versions[pkg] = (await Bun.file(join(commons, "node_modules", pkg, "package.json")).json()).version;
    }
    result.versions.commonsLockSha256 = command(["sha256sum", join(commons, "bun.lock")]).split(/\s/)[0];
  } else {
    await buildRust(!baselineArg);
    result.versions.serveSha256 = command(["sha256sum", rustServer]).split(/\s/)[0];
  }
  if (diagnostic === "no-sync") {
    command(["cc", "-shared", "-fPIC", join(import.meta.dir, "no-sync.c"), "-o", join(root, "no-sync.so")]);
  }
  if (!baselineArg) await makeBaseline();
  const data: Dataset = await Bun.file(join(baseline, "dataset.json")).json();
  result.baseline.inventory = data.inventory;
  result.baseline.disk = disk(join(baseline, dataName));
  result.initialIdleCheck = await idleCheck();
  console.log("Reserved CPU activity before launch", result.initialIdleCheck);
  if (paging && !result.initialIdleCheck.quiet) {
    throw new Error("reserved CPUs were busy before the paging run");
  }
  const invalidLevels: string[] = [];
  for (const concurrency of levelsToRun) {
    const directory = join(root, `c${concurrency}`);
    mkdirSync(directory);
    command(["cp", "-a", "--reflink=auto", join(baseline, dataName), join(directory, dataName)]);

    const start = performance.now();
    const mongo = side === "commons" ? await startMongo(directory) : undefined;
    const { processes, httpReadyMs } = await startHttp(directory, mongo);
    const stackReadyMs = performance.now() - start;
    if (diagnostic === "feed-profile") {
      result.feedProfile = await profileFeed(api, data, commons, databaseUri);
      await stop();
      break;
    }
    const sessions = await signIn(api, data, concurrency);
    const latenciesMs = sessions.map((sample) => sample.ms);
    const login = { latenciesMs, ...percentiles(latenciesMs), errors: 0 };
    console.log(`${configuration} c${concurrency} ready in ${stackReadyMs.toFixed(1)} ms; warming up`);
    const warmup = await measure(api, data, sessions, processes, warmSeconds, false, serialFeed, pageLimit);
    const level = { concurrency, httpReadyMs, stackReadyMs, processes, login, warmup,
      measurement: null as Awaited<ReturnType<typeof measure>> | null,
      diskAfter: null as ReturnType<typeof disk> | null,
      syncTrace: null as ReturnType<typeof syncTrace> | null,
      skippedSyncCalls: null as { fdatasync: number; fsync: number } | null,
    };
    result.levels.push(level);
    if (warmup.errorCount) {
      const error = `c${concurrency} warm-up had ${warmup.errorCount} errors`;
      invalidLevels.push(error);
      console.error(error);
      await stop();
      await save();
      continue;
    }
    const measurementStart = Date.now();
    level.measurement = await measure(api, data, sessions, processes, seconds, true, serialFeed, pageLimit);
    const measurementEnd = Date.now();
    await stop();
    if (diagnostic === "sync-trace") {
      level.syncTrace = syncTrace(directory, measurementStart, measurementEnd);
    }
    if (diagnostic === "no-sync") {
      const log = readFileSync(join(directory, "server.log.stderr"), "utf8");
      const calls = log.match(/skipped (\d+) fdatasync and (\d+) fsync calls/);
      if (!calls || Number(calls[1]) === 0) throw new Error("No-sync shim did not intercept journal syncs");
      level.skippedSyncCalls = { fdatasync: Number(calls[1]), fsync: Number(calls[2]) };
    }
    level.diskAfter = disk(join(directory, dataName));
    await save();
    const missing = kinds.filter((kind) => level.measurement!.results[kind].successes === 0);
    if (level.measurement.errorCount || missing.length) {
      const error = `c${concurrency} had ${level.measurement.errorCount} errors; unobserved: ${missing.join(", ") || "none"}`;
      invalidLevels.push(error);
      console.error(error);
      continue;
    }
    const count = Object.values(level.measurement.results).reduce((sum, kind) => sum + kind.successes, 0);
    console.log(`${configuration} c${concurrency}: ${count} successes, zero errors, ${(level.measurement.elapsedMs / 1000).toFixed(2)} s`);
  }
  if (invalidLevels.length) throw new Error(invalidLevels.join(" | "));
  result.valid = true;
} catch (error) {
  result.error = String(error);
  console.error(result.error);
  process.exitCode = 1;
} finally {
  await stop();
  result.finishedAt = new Date().toISOString();
  result.finalLoadAverage = loadavg();
  await save();
  console.log(output);
}
