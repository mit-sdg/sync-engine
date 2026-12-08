import { readFileSync } from "node:fs";
import { loadavg } from "node:os";

export const tickHz = Number(Bun.spawnSync(["getconf", "CLK_TCK"]).stdout.toString().trim());

export function processCpuSeconds(pid: number) {
  const stat = readFileSync(`/proc/${pid}/stat`, "utf8");
  const fields = stat.slice(stat.lastIndexOf(")") + 2).trim().split(/\s+/);
  return (Number(fields[11]) + Number(fields[12])) / tickHz;
}

export function reservedCpuTicks() {
  return [...readFileSync("/proc/stat", "utf8").matchAll(/^cpu([0-7])\s+([^\n]+)$/gm)]
    .map(([, cpu, values]) => {
      const [user, nice, system, idle, iowait, irq, softirq, steal] = values.trim().split(/\s+/).map(Number);
      const busy = user + nice + system + irq + softirq + steal;
      return { cpu: Number(cpu), busy, total: busy + idle + iowait };
    });
}

export async function idleCheck() {
  const before = reservedCpuTicks();
  await Bun.sleep(2000);
  const after = reservedCpuTicks();
  const usage = after.map((core, i) => ({
    cpu: core.cpu,
    busyPercent: 100 * (core.busy - before[i].busy) / (core.total - before[i].total),
  }));
  return {
    loadAverage: loadavg(),
    durationSeconds: 2,
    quiet: usage.length === 8 && usage.every((core) => core.busyPercent <= 5),
    usage,
  };
}
