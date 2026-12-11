import { readFileSync } from "node:fs";
import { loadavg } from "node:os";
import { processCpuSeconds, reservedCpuTicks, tickHz } from "./cpu.ts";
import { accounts } from "./accounts.ts";
import { Api } from "./api.ts";
import { type Dataset, random, seed } from "./populate.ts";

const mix = [
  "latest", "thread", "unread", "inbox", "profile",
  "latest", "thread", "unread", "inbox", "profile",
  "latest", "thread", "unread", "inbox", "profile", "thread",
  "reply", "reply", "reaction", "bookmark",
] as const;
type Kind = typeof mix[number];
export const kinds = [...new Set(mix)];
export const concurrencies = [1, 10, 50, 100];

type Entry = { startMs: number } & ({ ms: number; rows?: number } | { error: string });
type Process = { name: string; pid: number };

export function percentiles(samples: number[]) {
  const sorted = [...samples].sort((a, b) => a - b);
  const at = (p: number) => sorted[Math.ceil(p * sorted.length) - 1] ?? null;
  return { p50: at(0.5), p95: at(0.95), p99: at(0.99) };
}

export async function signIn(api: Api, data: Dataset, concurrency: number) {
  const sessions = [];
  for (let i = 1; i <= concurrency; i++) sessions.push(await api.login(i, data.users[i]));
  return sessions;
}

function sample(processes: Process[], start: number) {
  const samples = processes.map(({ name, pid }) => {
    const status = readFileSync(`/proc/${pid}/status`, "utf8");
    return {
      name, pid,
      cpuSeconds: processCpuSeconds(pid),
      rssKiB: Number(status.match(/^VmRSS:\s+(\d+)/m)?.[1]),
    };
  });
  return {
    tMs: performance.now() - start,
    processes: samples,
    clientCpuSeconds: processCpuSeconds(process.pid),
    reservedCpuTicks: reservedCpuTicks(),
  };
}

export async function measure(
  api: Api, data: Dataset, sessions: { cookie: string }[], processes: Process[],
  seconds: number, warmed: boolean, serialFeed: boolean, pageLimit?: number | null,
) {
  const samples = Object.fromEntries(kinds.map((kind) => [kind, [] as Entry[]])) as Record<Kind, Entry[]>;
  const page = pageLimit == null ? {} : { limit: pageLimit };
  const feedRows = Math.min(data.threads.length, pageLimit ?? Infinity);
  const loadAtStart = loadavg();
  const start = performance.now();
  const resources = [sample(processes, start)];
  let samplingError: unknown;
  const timer = setInterval(() => {
    try {
      resources.push(sample(processes, start));
    } catch (error) {
      samplingError = error;
    }
  }, 500);
  const deadline = start + seconds * 1000;
  let feedTail = Promise.resolve();
  const feedWaitMs: number[] = [];
  let unsentFeedIntents = 0;
  const admissionClosed = Bun.sleep(seconds * 1000);

  // Each user sees the same permutation and target stream on either server.
  // Separate warm-up/measurement streams use disjoint mutation targets.
  const run = async ({ cookie }: { cookie: string }, vu: number) => {
    const pick = random(seed ^ (sessions.length * 65537 + vu + (warmed ? 0 : 0x808080)));
    const order = [...mix];
    for (let i = order.length - 1; i > 0; i--) {
      const swap = pick(i + 1);
      [order[i], order[swap]] = [order[swap], order[i]];
    }
    if (sessions.length === 1) {
      // Give the short sequential pass a chance to sample every operation.
      const firstPass = ["profile", "unread", "reaction", "bookmark", "reply", "inbox", "thread", "latest"] as const;
      for (const kind of firstPass) order.splice(order.indexOf(kind), 1);
      order.unshift(...firstPass);
    }
    const saved = new Set<string>();
    const reacted = new Set<string>();
    const half = Math.floor(data.replies.length / 2);
    // Four levels each have their own students' bookmark and reaction targets
    // even when the caller reuses a running store across levels.
    const partition = concurrencies.indexOf(sessions.length);
    const width = Math.floor(half / concurrencies.length);
    const offset = (warmed ? 0 : half) + partition * width;

    for (let n = 0; performance.now() < deadline; n++) {
      const kind = order[n % order.length];
      const thread = data.threads[pick(data.threads.length)];
      const profile = vu + 1;
      const target = data.replies[offset + pick(width)];
      let startedAt = performance.now();
      const call: Api["call"] = (...args) => {
        startedAt = performance.now();
        return api.call(...args);
      };
      try {
        let result;
        switch (kind) {
          case "latest": {
            const requestFeed = () => call("/threads/latest", page, cookie, (v) =>
              Array.isArray(v.conversations) && v.conversations.length === feedRows &&
              api.adapter.date(v.conversations[0]?.createdAt));
            if (!serialFeed) {
              result = await requestFeed();
              break;
            }
            const queuedAt = performance.now();
            const before = feedTail;
            const slot = Promise.withResolvers<void>();
            feedTail = slot.promise;
            try {
              await Promise.race([before, admissionClosed]);
              if (performance.now() >= deadline) {
                unsentFeedIntents++;
                return;
              }
              feedWaitMs.push(performance.now() - queuedAt);
              result = await requestFeed();
            } finally {
              slot.resolve();
            }
            break;
          }
          case "thread":
            result = await call("/threads/get", { conversation: thread.conversation }, cookie, (v) =>
              Array.isArray(v.thread) && v.thread[0]?.item === thread.post &&
              api.adapter.date(v.thread[0]?.post?.createdAt));
            break;
          case "unread":
            result = await call("/unread/count", { scope: thread.conversation }, cookie, (v) =>
              Number.isSafeInteger(v.count) && v.count >= 0);
            break;
          case "inbox":
            result = await call("/notifications/inbox", page, cookie, (v) =>
              Array.isArray(v.notifications) && v.notifications.length <= (pageLimit ?? Infinity) &&
              (v.notifications.length === 0 || api.adapter.date(v.notifications[0].createdAt)));
            break;
          case "profile":
            result = await call("/profiles/get", { user: data.users[profile] }, cookie, (v) =>
              v.profile?.displayName === accounts[profile].displayName);
            break;
          case "reply":
            result = await call("/threads/reply", {
              parent: thread.node,
              content: `Follow-up from student ${vu + 1}, request ${n + 1}. The worked example helped.`,
            }, cookie, "post");
            break;
          case "reaction": {
            const active = reacted.has(target);
            result = await call(active ? "/reactions/remove" : "/reactions/add", {
              target, kind: "helpful",
            }, cookie, active ? (v) => v.ok === true : "reaction");
            if (active) reacted.delete(target);
            else reacted.add(target);
            break;
          }
          case "bookmark": {
            const active = saved.has(target);
            result = await call(active ? "/bookmarks/unsave" : "/bookmarks/save", {
              item: target,
            }, cookie, "bookmark");
            if (active) saved.delete(target);
            else saved.add(target);
            break;
          }
        }
        const entry: Entry = { startMs: result.startedAt - start, ms: result.ms };
        if (pageLimit !== undefined) {
          if (kind === "latest") entry.rows = result.value.conversations.length;
          if (kind === "inbox") entry.rows = result.value.notifications.length;
        }
        samples[kind].push(entry);
      } catch (failure) {
        samples[kind].push({ startMs: startedAt - start, error: String(failure) });
        console.error(`VU ${vu + 1} ${kind}: ${failure}`);
        return;
      }
    }
  };

  try {
    await Promise.all(sessions.map(run));
  } finally {
    clearInterval(timer);
  }
  if (samplingError) throw samplingError;
  const elapsedMs = performance.now() - start;
  resources.push(sample(processes, start));
  const last = resources.at(-1)!;
  const initial = resources[0];
  const reservedSeconds = last.reservedCpuTicks.reduce((sum, core, i) =>
    sum + (core.busy - initial.reservedCpuTicks[i].busy) / tickHz, 0);
  const serverSeconds = last.processes.reduce((sum, server, i) =>
    sum + server.cpuSeconds - initial.processes[i].cpuSeconds, 0);
  const clientSeconds = last.clientCpuSeconds - initial.clientCpuSeconds;
  const unassignedCpuCores = Math.max(0, (reservedSeconds - serverSeconds - clientSeconds) / (last.tMs / 1000));
  const processTotals = last.processes.map(({ name, cpuSeconds }, i) => ({
    name,
    cpuPercentOfOneCore: 100 * (cpuSeconds - resources[0].processes[i].cpuSeconds) / (last.tMs / 1000),
    peakSampledRssKiB: Math.max(...resources.map((entry) => entry.processes[i].rssKiB)),
  }));
  const results = Object.fromEntries(kinds.map((kind) => {
    const latenciesMs = samples[kind].flatMap((entry) => "ms" in entry ? [entry.ms] : []);
    const errors = samples[kind].flatMap((entry) => "error" in entry ? [entry.error] : []);
    return [kind, {
      successes: latenciesMs.length,
      requestsPerSecond: latenciesMs.length / (elapsedMs / 1000),
      errors,
      ...percentiles(latenciesMs),
      latenciesMs,
      samples: samples[kind],
    }];
  }));
  return {
    seconds, elapsedMs, startedAtUnixMs: performance.timeOrigin + start, loadAtStart, loadAtEnd: loadavg(), results,
    unsentFeedIntents, feedWaitMs,
    errorCount: kinds.reduce((sum, kind) => sum + results[kind].errors.length, 0),
    peakCombinedRssKiB: Math.max(...resources.map(({ processes }) =>
      processes.reduce((sum, process) => sum + process.rssKiB, 0))),
    unassignedCpuCores, processTotals, resources,
  };
}
