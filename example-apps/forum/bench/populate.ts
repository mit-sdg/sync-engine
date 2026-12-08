import { Api } from "./api.ts";
import { studentCount } from "./accounts.ts";

export const seed = 0x5eedface;

export function random(initial: number) {
  let state = initial >>> 0;
  return (bound: number) => {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return (state >>> 0) % bound;
  };
}

type Thread = { conversation: string; node: string; post: string };
export type Dataset = Awaited<ReturnType<typeof populate>>;

export async function populate(api: Api, users: string[]) {
  const pick = random(seed);
  const student = () => 1 + pick(studentCount);
  const threads: Thread[] = [];
  const replies: string[] = [];
  const sessions: string[] = [];
  const long = [300, 250, 200, 150, 100];
  const replyCounts = Array.from({ length: 100 }, (_, i) => long[i] ?? (21 + Number(i < 10)));
  // Distribute exactly 2,000 replies over the other 95 threads.

  for (const [index, user] of users.entries()) {
    sessions.push((await api.login(index, user)).cookie);
  }

  const send = (actor: number, path: string, input: Record<string, unknown>, check: string) =>
    api.call(path, input, sessions[actor], check).then(({ value }) => value);

  console.log("Creating threads, subscriptions, tags and pins");
  for (let t = 0; t < 100; t++) {
    const row = await send(student(), "/threads/create", {
      content: `# Week ${1 + (t % 12)} discussion ${t + 1}\n\nCan someone explain **example ${t + 1}** from the reading?`,
      ...(api.commonsMain ? { holders: ["standing:everyone"] } : {}),
    }, "conversation");
    if (!api.adapter.identity.test(row.node) || !api.adapter.identity.test(row.post)) {
      throw new Error("create thread returned invalid node or post");
    }
    threads.push({ conversation: row.conversation, node: row.node, post: row.post });
  }

  const scope = api.commonsMain ? null : await api.forum();
  for (let i = 0; i < 150; i++) {
    await send(i + 1, "/subscriptions/subscribe", {
      target: threads[pick(threads.length)].conversation,
    }, "subscription");
  }
  const tags: string[] = [];
  for (const name of ["question", "reading", "assignment", "resources", "logistics", "discussion"]) {
    tags.push((await send(0, "/tags/create", { name }, "tag")).tag);
  }
  for (const [index, thread] of threads.entries()) {
    await send(0, "/tags/add", { target: thread.post, tag: tags[pick(tags.length)] }, "target");
    if (index < 5) {
      if (api.commonsMain) {
        await send(0, "/discussions/pin", { conversation: thread.conversation }, "conversation");
      } else {
        await send(0, "/pins/pin", { item: thread.post, scope, priority: index + 1 }, "pin");
      }
    }
  }

  console.log("Creating replies");
  for (const [t, thread] of threads.entries()) {
    for (let n = 0; n < replyCounts[t]; n++) {
      const author = student();
      const mention = n % 23 === 0 ? ` @student${String(student()).padStart(3, "0")}` : "";
      const row = await send(author, "/threads/reply", {
        parent: thread.node,
        content: `Reply ${n + 1} to discussion ${t + 1}. I tried the worked example and got the same result.${mention}`,
      }, "post");
      replies.push(row.post);
    }
    if ((t + 1) % 20 === 0) console.log("Replies created:", replies.length);
  }

  console.log("Creating reactions and bookmarks");
  const posts = [...threads.map((thread) => thread.post), ...replies];
  for (let i = 1; i <= studentCount; i++) {
    const reacted = new Set<number>();
    while (reacted.size < 10) reacted.add(pick(posts.length));
    for (const index of reacted) {
      await send(i, "/reactions/add", { target: posts[index], kind: "like" }, "reaction");
    }
    if (i <= 200) {
      await send(i, "/bookmarks/save", { item: threads[pick(threads.length)].post }, "bookmark");
    }
    if (i % 100 === 0) console.log("Reactions created:", i * 10);
  }

  const latest = await api.call("/threads/latest", {}, sessions[1], (value) =>
    Array.isArray(value.conversations) && value.conversations.length === threads.length &&
    value.conversations.every((row: any) => api.adapter.date(row.createdAt)));
  const expectedThreads = new Map(threads.map((thread, i) => [thread.conversation, replyCounts[i]]));
  for (const row of latest.value.conversations) {
    if (expectedThreads.get(row.conversation) !== row.replyCount || row.tags.length !== 1) {
      throw new Error(`seeded feed mismatch for ${row.conversation}`);
    }
    expectedThreads.delete(row.conversation);
  }
  const inventory = {
    students: studentCount, admins: 1, threads: threads.length, replies: replies.length,
    reactions: 5000, bookmarks: 200, subscriptions: 150, tags: tags.length, pins: 5,
    replyCounts,
  };
  return { users, threads, replies, inventory };
}
