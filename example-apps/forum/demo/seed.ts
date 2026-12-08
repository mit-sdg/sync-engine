// Temporary demo fixtures. Content uses the same HTTP routes as Commons.
import type { Requests } from "../client";

const origin = process.env.FORUM_ORIGIN ?? "http://127.0.0.1:8300";
const password = "CommonsDemo2026!";
const accounts = {
  maya: "Maya Chen",
  lina: "Lina Brooks",
  noah: "Noah Silva",
  samira: "Samira Patel",
} as const;

if (process.argv.includes("--accounts")) {
  for (const [user, name] of Object.entries(accounts)) {
    console.log([user, password, name, `${user}@example.edu`].join("\t"));
  }
  process.exit(0);
}

async function login(username: keyof typeof accounts) {
  let cookie = "";
  async function call<P extends keyof Requests>(
    path: P, body: Requests[P]["input"],
  ): Promise<Requests[P]["answer"]> {
    const headers = new Headers({ "Content-Type": "application/json" });
    if (cookie) headers.set("Cookie", cookie);
    const response = await fetch(`${origin}/api${path}`, {
      method: "POST", headers, body: JSON.stringify(body),
    });
    const answer = await response.json();
    if (!response.ok) throw new Error(`${path}: ${response.status} ${JSON.stringify(answer)}`);
    const issued = response.headers.getSetCookie()[0];
    if (issued) cookie = issued.split(";", 1)[0];
    return answer as Requests[P]["answer"];
  }
  await call("/auth/login", { username, password });
  return call;
}

const maya = await login("maya");
const lina = await login("lina");
const noah = await login("noah");
const samira = await login("samira");
await maya("/profiles/setBio", { bio: "I teach the studio. Ask me about field notes, interviews, or the model shop." });
await lina("/profiles/setBio", { bio: "I’m studying public spaces and sketching bus stops around the city." });
await noah("/profiles/setBio", { bio: "Interested in maps, bicycle routes, and what people notice on a familiar walk." });
await samira("/profiles/setBio", { bio: "I make paper prototypes and try them out before opening my laptop." });

const { category: announcements } = await maya("/categories/create", {
  name: "Announcements", description: "Studio news and reminders",
});
const { category: studio } = await maya("/categories/create", {
  name: "Studio Q&A", description: "Questions and ideas from the design studio",
});
const { tag: fieldwork } = await maya("/tags/create", { name: "fieldwork" });
const { tag: critique } = await maya("/tags/create", { name: "critique" });
const { tag: resources } = await maya("/tags/create", { name: "resources" });

const welcome = await maya("/threads/create", {
  content: "# Welcome to the design studio\n\nUse this forum to compare observations, ask for feedback, and share ideas in progress. Introduce yourself below with one public space you’d like to study.",
});
const question = await lina("/threads/create", {
  content: "# What makes a bus stop feel welcoming?\n\nOn my walk I noticed that people wait under the bookstore awning even when the shelter is empty. Has anyone found a good way to record where people choose to wait?",
});
const sketch = await noah("/threads/create", {
  content: "# Sketch swap before Thursday’s critique\n\nI’m bringing two maps of the same walk: one drawn from memory and one drawn as I went. What did your memory leave out?",
});
const reading = await samira("/threads/create", {
  content: "# Three prompts for a first field visit\n\n1. Who stops here, and for how long?\n2. What changes at the edge of the space?\n3. Which details would you miss if you passed through quickly?",
});

await maya("/categories/assign", { item: welcome.post, category: announcements });
for (const topic of [question, sketch, reading]) {
  await maya("/categories/assign", { item: topic.post, category: studio });
}
await maya("/tags/add", { target: question.post, tag: fieldwork });
await maya("/tags/add", { target: sketch.post, tag: critique });
await maya("/tags/add", { target: reading.post, tag: resources });
const { forum } = await maya("/forum", {});
for (const scope of [forum, welcome.conversation]) {
  await maya("/pins/pin", { item: welcome.post, scope, priority: 10 });
}

await lina("/threads/reply", { parent: welcome.node, content: "I’m looking at the covered walkways near the transit station." });
await samira("/threads/reply", { parent: welcome.node, content: "I’m observing how people move the chairs in the library courtyard." });
await noah("/threads/reply", {
  parent: question.node,
  content: "@lina I use one dot per person on a quick plan, with a different color every five minutes. The cluster shows up quickly.",
});
await samira("/threads/reply", {
  parent: question.node,
  content: "Try visiting once in the morning and once in the afternoon. The shade might move more than you expect.",
});
await lina("/threads/reply", { parent: sketch.node, content: "I forgot the service alley entirely, even though it’s the part of the walk I pay most attention to." });
await maya("/threads/reply", { parent: reading.node, content: "These are good starting prompts. Add the time and weather to every sketch so you can compare visits later." });
await lina("/reactions/add", { target: welcome.post, kind: "👍" });
await noah("/reactions/add", { target: question.post, kind: "👍" });
await samira("/reactions/add", { target: question.post, kind: "❤️" });
await lina("/bookmarks/save", { item: reading.post });

for (const account of [maya, lina, noah, samira]) await account("/auth/logout", {});
console.log("Seeded four accounts, four discussions, six replies, and forum activity.");
