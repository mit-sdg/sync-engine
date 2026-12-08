// Temporary Commons demo only. Bind to loopback and let Rust own the session.
import { createClient } from "../client";

const forumOrigin = process.env.FORUM_ORIGIN ?? "http://127.0.0.1:8300";
const client = createClient({ baseUrl: forumOrigin });

// The generated client keeps its route table private. Read its JSON literals
// without executing source or copying the response schema into the shim.
type Shape =
  | string
  | ["row", [string, Shape][]]
  | ["nullable" | "optional" | "list" | "set", Shape]
  | ["identity" | "classification", string[]];

const generated = await Bun.file(new URL("../client.ts", import.meta.url)).text();
const routes = new Map<string, Shape>();
for (const [, path, answer] of generated.matchAll(
  /^    path: ("[^"]+"),\n(?:    (?!path:|answer:)[^\n]+\n)*    answer: (.+),$/gm,
)) {
  routes.set(JSON.parse(path), JSON.parse(answer));
}
if (routes.size !== Object.keys(client.requests).length) {
  throw new Error("Could not read the generated forum route table");
}
const forum = await client.requests["/forum"]({});
if (!forum.ok) throw new Error(`Could not resolve the forum identity: ${forum.error}`);
const forumId = forum.value.forum;

const publicErrors: Record<number, string> = {
  400: "INVALID_REQUEST",
  401: "UNAUTHORIZED",
  403: "FORBIDDEN",
  404: "NOT_FOUND",
  409: "CONFLICT",
  500: "INTERNAL_ERROR",
};

function failure(status: number, headers?: Headers) {
  const error = publicErrors[status] ?? (status < 500 ? "INVALID_REQUEST" : "INTERNAL_ERROR");
  return Response.json({ error }, { status, headers });
}

function translate(value: unknown, shape: Shape): unknown {
  if (value == null) return value;
  if (typeof shape === "string") {
    if (shape === "time") return new Date(value as number).toISOString();
    if (shape === "decimal") return Number(value);
    return value;
  }
  switch (shape[0]) {
    case "classification":
      return shape[1].includes(value as string) ? (value as string).toLowerCase() : value;
    case "list":
    case "set":
      return (value as unknown[]).map((item) => translate(item, shape[1]));
    case "nullable":
    case "optional":
      return translate(value, shape[1]);
    case "row": {
      const row = { ...value as Record<string, unknown> };
      for (const [field, fieldShape] of shape[1]) {
        if (Object.hasOwn(row, field)) row[field] = translate(row[field], fieldShape);
      }
      return row;
    }
    case "identity":
      return value;
  }
}

const roleWithContext = new Set(["/api/roles/can", "/api/roles/forUser", "/api/roles/grant", "/api/roles/revoke"]);

async function adaptInput(path: string, input: Record<string, unknown>): Promise<Response | undefined> {
  if (roleWithContext.has(path)) {
    if (input.context === "forum") input.context = forumId;
    if (typeof input.user === "string" && !input.user.startsWith("Authenticating.Users~")) {
      const result = await client.requests["/users/resolve"]({ ref: input.user });
      if (!result.ok) return failure(500);
      if (!result.value.user) return failure(404);
      input.user = result.value.user;
    }
  }
  if (path.startsWith("/api/pins/") && input.scope === "forum") input.scope = forumId;
  if (path === "/api/roles/grant" || path === "/api/roles/get") {
    if (typeof input.role === "string" && !input.role.startsWith("Roling.Roles~")) {
      const result = await client.requests["/roles/list"]({});
      if (!result.ok) return failure(500);
      const role = result.value.roles.find(({ name }) => name === input.role);
      if (!role) return failure(404);
      input.role = role.role;
    }
  }
}

const server = Bun.serve({
  hostname: "127.0.0.1",
  port: Number(process.env.DEMO_SHIM_PORT ?? "4300"),
  async fetch(request) {
    const path = new URL(request.url).pathname;
    // Commons probes for a seat on every signed-in screen. The Rust forum has
    // no seats. Check the session upstream before returning that absence.
    const seatProbe = path === "/api/roster/me";
    const upstreamPath = seatProbe ? "/api/auth/me" : path;
    const shape = routes.get(upstreamPath);
    if (!shape) return failure(404);
    if (request.method !== "POST") return failure(405);
    if (request.headers.get("content-type")?.split(";")[0].trim().toLowerCase() !== "application/json") {
      return failure(415);
    }
    const input = await request.json().catch(() => null);
    if (input === null || typeof input !== "object" || Array.isArray(input)) return failure(400);

    try {
      const rejected = await adaptInput(path, input);
      if (rejected) return rejected;

      const upstreamHeaders = new Headers({ "Content-Type": "application/json" });
      for (const key of ["Cookie", "Origin"]) {
        const value = request.headers.get(key);
        if (value !== null) upstreamHeaders.set(key, value);
      }
      const upstream = await fetch(forumOrigin + upstreamPath, {
        method: "POST",
        headers: upstreamHeaders,
        body: JSON.stringify(input),
        redirect: "error",
      });
      const headers = new Headers({ "Cache-Control": "private, no-store" });
      for (const cookie of upstream.headers.getSetCookie()) headers.append("Set-Cookie", cookie);
      if (!upstream.ok) {
        await upstream.body?.cancel();
        return failure(upstream.status, headers);
      }

      if (seatProbe) {
        await upstream.body?.cancel();
        return Response.json({ seat: null }, { headers });
      }
      const answer = translate(await upstream.json(), shape);
      if (path === "/api/notifications/inbox") {
        const inbox = answer as { notifications: { post: unknown; actor: unknown }[] };
        for (const note of inbox.notifications) {
          note.post ??= { author: null, content: null, createdAt: null, editedAt: null };
          note.actor ??= { user: null, username: null, displayName: null, avatar: null };
        }
      }
      return Response.json(answer, { headers });
    } catch (error) {
      console.error(`Forum shim failed on ${path}`, error);
      return failure(500);
    }
  },
});
console.log(`Forum demo shim listening on ${server.url}`);
