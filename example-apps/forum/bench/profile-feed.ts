import { pathToFileURL } from "node:url";
import v8 from "node:v8";
import { Api } from "./api.ts";
import type { Dataset } from "./populate.ts";

/** Profile only this isolated benchmark database, which the runner copied from the seed. */
export async function profileFeed(api: Api, data: Dataset, commons: string, uri: string) {
  v8.startupSnapshot.isBuildingSnapshot = () => false;
  const { MongoClient } = await import(pathToFileURL(commons + "/node_modules/mongodb/lib/index.js").href);
  const client = await MongoClient.connect(uri + "?appName=forum-bench-profiler");
  const database = client.db();
  const samples = [];
  try {
    const { cookie } = await api.login(1, data.users[1]);
    const feed = () => api.call("/threads/latest", {}, cookie, (response) =>
      Array.isArray(response.conversations) && response.conversations.length === data.threads.length);
    await feed();
    for (let i = 0; i < 3; i++) {
      // MongoDB profiles into a capped collection. Size it for the older fan-out.
      await database.command({ profile: 0 });
      if (await database.listCollections({ name: "system.profile" }).hasNext()) {
        await database.collection("system.profile").drop();
      }
      await database.createCollection("system.profile", { capped: true, size: 128 * 1024 * 1024 });
      await database.command({ profile: 2 });
      const { ms, value } = await feed();
      await database.command({ profile: 0 });
      const grouped = await database.collection("system.profile").aggregate([
        { $match: { appName: "forum-bench-http", ns: { $not: /^forumbench\.reasoning\./ } } },
        { $group: { _id: { namespace: "$ns", operation: "$op" }, count: { $sum: 1 }, mongoMs: { $sum: "$millis" } } },
        { $sort: { count: -1, "_id.namespace": 1, "_id.operation": 1 } },
      ]).toArray();
      const capped = await database.command({ collStats: "system.profile" });
      if (capped.size > 100 * 1024 * 1024) throw new Error("profile collection may have rolled over");
      const operations = grouped.reduce((sum: number, row: { count: number }) => sum + row.count, 0);
      if (operations === 0) throw new Error("No HTTP application's MongoDB operations were profiled");
      samples.push({ httpMs: ms, conversations: value.conversations.length, operations, grouped });
    }
    return samples;
  } finally {
    await database.command({ profile: 0 }).catch(() => undefined);
    await client.close();
  }
}
