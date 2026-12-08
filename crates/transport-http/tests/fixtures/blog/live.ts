import assert from "node:assert/strict";
import { createClient, type Decimal } from "./client";

const baseUrl = Bun.argv[2];
const originalFetch = globalThis.fetch;
const deadline = setTimeout(() => {
  throw new Error("Blog client test timed out");
}, 10_000);

let cookie: string | undefined;

// Bun fetch has no browser cookie jar. Carry the real response cookie to the next call.
globalThis.fetch = async (url, init) => {
  assert.equal(new URL(String(url)).origin, new URL(baseUrl).origin);
  assert.equal(init?.credentials, "include");
  const headers = new Headers(init?.headers);
  if (cookie) headers.set("Cookie", cookie);
  const response = await originalFetch(url, { ...init, headers });
  const issued = response.headers.get("Set-Cookie");
  if (issued) {
    assert.match(issued, /^__Host-blog=/);
    cookie = /; Max-Age=0;/.test(issued) ? undefined : issued.split(";")[0];
  }
  return response;
};

try {
  const client = createClient({ baseUrl, credentials: "include" });
  assert.deepEqual(await client.requests.sessionUser({}), { ok: false, error: "Unauthorized" });

  const registered = await client.call("register", { name: "ari" });
  assert(registered.ok);
  const { user } = registered.value;
  assert.deepEqual(await client.requests.beginSession({ subject: user }), {
    ok: true, value: { active: true },
  });
  assert(cookie);
  assert.deepEqual(await client.requests.sessionUser({}), { ok: true, value: { user } });

  const created = await client.requests.createPost({ author: user, body: "The first post" });
  assert(created.ok);
  const { post } = created.value;
  assert.deepEqual(await client.call("readPost", { post }), {
    ok: true, value: { author: null, body: "The first post" },
  });
  const published = await client.requests["/posts/publish"]({ post });
  assert(published.ok);
  assert(Number.isSafeInteger(published.value.publishedAt));
  assert.deepEqual(await client.requests["/posts/publish"]({ post }), {
    ok: false, error: "AlreadyPublished",
  });
  assert.deepEqual(await client.requests.rejectAfterEnqueue({ author: user, body: "Kept" }), {
    ok: false, error: "DeliberateRejection", committed: true,
  });
  assert.deepEqual(await client.requests.postCount({}), { ok: true, value: 2 });

  assert.deepEqual(await client.requests.echoDecimal("9007199254740991.5" as Decimal), {
    ok: true, value: "9007199254740991.5",
  });
  const fault = await client.requests.unsafeChoices({});
  assert(!fault.ok && fault.error === "InternalError" && fault.trace);
  assert.deepEqual(await client.requests.logout({}), { ok: true, value: { ok: true } });
  assert.equal(cookie, undefined);

  globalThis.fetch = async () => new Response("<html>Bad Gateway</html>", { status: 502 });
  assert.deepEqual(await client.requests.readPost({ post }), {
    ok: false, error: "InvalidResponse",
  });
  globalThis.fetch = async () => Response.json(
    { error: "UnexpectedCode", committed: true, trace: "example" }, { status: 409 },
  );
  assert.deepEqual(await client.requests.readPost({ post }), {
    ok: false, error: "InvalidResponse", committed: true, trace: "example",
  });

  globalThis.fetch = async () => Response.json(
    { error: "InternalError", committed: true, trace: "http-1" }, { status: 500 },
  );
  assert.deepEqual(await client.requests.readPost({ post }), {
    ok: false, error: "InternalError", committed: true, trace: "http-1",
  });

  const invalid = { ok: false, error: "InvalidResponse" };
  for (const body of [null, [], {}, { user: post }, { user: "Accounting.Users~0" },
    { user: "Accounting.Users~18446744073709551616" }]) {
    globalThis.fetch = async () => Response.json(body);
    assert.deepEqual(await client.requests.register({ name: "ari" }), invalid);
  }

  for (const body of [9007199254740992, 1.5, "1"]) {
    globalThis.fetch = async () => Response.json(body);
    assert.deepEqual(await client.requests.postCount({}), invalid);
  }
  for (const body of [1, "1e2", "1.", "1\n"]) {
    globalThis.fetch = async () => Response.json(body);
    assert.deepEqual(await client.requests.echoDecimal(1), invalid);
  }

  const row = { post, body: "Valid", status: null, topics: [] };
  globalThis.fetch = async () => Response.json([row]);
  assert.deepEqual(await client.requests.feed({}), { ok: true, value: [row] });
  for (const body of [row, [{ ...row, body: null }], [{ ...row, status: "Other" }],
    [{ ...row, topics: [{ category: post }] }]]) {
    globalThis.fetch = async () => Response.json(body);
    assert.deepEqual(await client.requests.feed({}), invalid);
  }

  for (const value of [{ active: true }, { active: true, note: null },
    { active: true, note: "hello" }]) {
    globalThis.fetch = async () => Response.json(value);
    assert.deepEqual(await client.requests.beginSession({ subject: user }), { ok: true, value });
  }
  for (const body of [{ active: true, note: 1 }, { active: true, token: [] }]) {
    globalThis.fetch = async () => Response.json(body);
    assert.deepEqual(await client.requests.beginSession({ subject: user }), invalid);
  }

  for (const metadata of [{ committed: "true" }, { committed: false }, { trace: 5 }, { at: null }]) {
    globalThis.fetch = async () => Response.json(
      { error: "PostMissing", ...metadata }, { status: 404 },
    );
    assert.deepEqual(await client.requests.readPost({ post }), invalid);
  }

  const controller = new AbortController();
  globalThis.fetch = async (_url, init) => {
    assert.equal(init?.signal, controller.signal);
    return new Promise((_resolve, reject) => {
      controller.signal.addEventListener("abort", () => reject(controller.signal.reason));
    });
  };
  const pending = [
    client.call("readPost", { post }, controller.signal),
    client.requests.readPost({ post }, controller.signal),
  ];
  controller.abort();
  for (const outcome of await Promise.all(pending)) {
    assert.deepEqual(outcome, { ok: false, error: "NetworkError" });
  }

  let attempts = 0;
  globalThis.fetch = async () => {
    attempts++;
    throw new TypeError("Failed to fetch");
  };
  for (const size of [NaN, Infinity, 1.5, Number.MAX_SAFE_INTEGER + 1]) {
    assert.deepEqual(await client.requests.feed({ size }), { ok: false, error: "InvalidInput" });
  }
  assert.equal(attempts, 0);
  assert.deepEqual(await client.requests.readPost({ post }), { ok: false, error: "NetworkError" });
  assert.equal(attempts, 1);
} finally {
  clearTimeout(deadline);
  globalThis.fetch = originalFetch;
}
