import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

export function syncTrace(directory: string, startMs: number, endMs: number) {
  const threads = [];
  for (const file of readdirSync(directory).filter((name) => /^sync\.\d+$/.test(name))) {
    const calls = [...readFileSync(join(directory, file), "utf8").matchAll(
      /^([\d.]+)\s+(f(?:data)?sync)\([^\n]*\)\s+=\s+0\s+<([\d.]+)>$/gm,
    )].flatMap(([, start, operation, seconds]) => {
      const begin = Number(start) * 1000;
      const ms = Math.min(endMs, begin + Number(seconds) * 1000) - Math.max(startMs, begin);
      return ms > 0 ? [{ operation, startMs: begin, ms }] : [];
    });
    if (calls.length) {
      threads.push({
        tid: Number(file.slice(5)),
        calls,
        elapsedMs: calls.reduce((sum, call) => sum + call.ms, 0),
      });
    }
  }
  threads.sort((a, b) => b.elapsedMs - a.elapsedMs);
  if (!threads.length) throw new Error("No completed sync calls in the traced interval");
  return { startMs, endMs, threads, busiestThreadWallShare: threads[0].elapsedMs / (endMs - startMs) };
}
