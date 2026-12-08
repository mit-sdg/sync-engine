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
  const namedFault = await client.requests.applicationError("InternalError");
  assert(!namedFault.ok && namedFault.error === "InternalError" && namedFault.trace?.startsWith("http-"));
  assert.deepEqual(await client.requests.logout({}), { ok: true, value: { ok: true } });
  assert.equal(cookie, undefined);

  const invalidResponse = (status: number) => ({ ok: false, error: "InvalidResponse", status });
  const invalid = invalidResponse(200);
  for (const status of [429, 502, 504]) {
    globalThis.fetch = async () => new Response("<html>Proxy error</html>", { status });
    assert.deepEqual(await client.requests.readPost({ post }), invalidResponse(status));
  }
  globalThis.fetch = async () => Response.json({ message: "Try again" }, { status: 429 });
  assert.deepEqual(await client.requests.readPost({ post }), invalidResponse(429));

  for (const [status, error] of [
    [409, { error: "UnexpectedCode", committed: true, trace: "example" }],
    [502, { error: "InternalError" }],
    [500, { error: "InternalError" }],
    [502, { error: "InternalError", trace: "http-1" }],
    [500, { error: "InternalError", trace: "" }],
    [500, { error: "InternalError", committed: true, trace: "http-1" }],
    [409, { error: "PostMissing" }],
    [404, { error: "PostMissing", trace: "1" }],
    [404, { error: "PostMissing", at: "/post" }],
    [404, { error: "PostMissing", extra: true }],
    [404, { error: "PostMissing", committed: true }],
  ] as const) {
    globalThis.fetch = async () => Response.json(error, { status });
    assert.deepEqual(await client.requests.readPost({ post }), invalidResponse(status), JSON.stringify(error));
  }

  globalThis.fetch = async () => Response.json({ error: "PostMissing" }, { status: 404 });
  assert.deepEqual(await client.requests.readPost({ post }), { ok: false, error: "PostMissing" });
  globalThis.fetch = async () => Response.json({ error: "BadInput", at: "/post" }, { status: 400 });
  assert.deepEqual(await client.requests.readPost({ post }), { ok: false, error: "BadInput" });

  const publish = () => client.requests["/posts/publish"]({ post });
  for (const [status, error] of [
    [503, { error: "Unavailable", committed: true }],
    [409, { error: "AlreadyPublished", committed: true }],
    [500, { error: "InternalError", committed: true, trace: "1" }],
  ] as const) {
    globalThis.fetch = async () => Response.json(error, { status });
    assert.deepEqual(await publish(), invalidResponse(status));
  }
  globalThis.fetch = async () => Response.json(
    { error: "InternalError", committed: true, trace: "http-1" }, { status: 500 },
  );
  assert.deepEqual(await publish(), {
    ok: false, error: "InternalError", committed: true, trace: "http-1",
  });

  for (const [error, status] of [
    ["BadInput", 400], ["Unauthorized", 401], ["Forbidden", 403], ["NotFound", 404],
    ["MethodNotAllowed", 405], ["RequestTimeout", 408], ["PayloadTooLarge", 413],
    ["UnsupportedMediaType", 415], ["Unavailable", 503],
  ] as const) {
    globalThis.fetch = async () => Response.json({ error }, { status });
    assert.deepEqual(await client.requests.readPost({ post }), { ok: false, error });
    globalThis.fetch = async () => Response.json({ error }, { status: 502 });
    assert.deepEqual(await client.requests.readPost({ post }), invalidResponse(502));
  }

  for (const body of [null, [], {}, { user: post }, { user: "Accounting.Users~0" },
    { user: "Accounting.Users~18446744073709551616" }]) {
    globalThis.fetch = async () => Response.json(body);
    assert.deepEqual(await client.requests.register({ name: "ari" }), invalid);
  }

  for (const body of [9007199254740992, 1.5, "1"]) {
    globalThis.fetch = async () => Response.json(body);
    assert.deepEqual(await client.requests.postCount({}), invalid);
  }
  for (const text of ["9007199254740990.5", "1e-400", "-1e-400", "9007199254740992"]) {
    globalThis.fetch = async () => new Response(text);
    assert.deepEqual(await client.requests.postCount({}), invalid);
    globalThis.fetch = async () => new Response(`{"publishedAt":${text}}`);
    assert.deepEqual(await client.requests["/posts/publish"]({ post }), invalid);
  }
  for (const text of ["1e2", "-120.00e-1", "0e-99999", "90071992547409910e-1", "1.0", "01", "-01"]) {
    globalThis.fetch = async () => new Response(text);
    assert.deepEqual(await client.requests.postCount({}), invalid);
  }
  for (const value of [100, -12, 0, Number.MAX_SAFE_INTEGER, Number.MIN_SAFE_INTEGER]) {
    globalThis.fetch = async () => new Response(String(value));
    assert.deepEqual(await client.requests.postCount({}), { ok: true, value });
  }
  const numericText = 'An escaped "1e-400" and backslash \\';
  globalThis.fetch = async () => Response.json({ author: null, body: numericText });
  assert.deepEqual(await client.requests.readPost({ post }), {
    ok: true, value: { author: null, body: numericText },
  });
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

  const extendedFeed = [{ ...row, topics: [{ category: "Topics.Categories~1", extra: true }] }];
  globalThis.fetch = async () => Response.json(extendedFeed);
  assert.deepEqual(await client.requests.feed({}), { ok: true, value: extendedFeed });
  globalThis.fetch = async () => Response.json([row, row]);
  assert.deepEqual(await client.requests.feed({}), { ok: true, value: [row, row] });
  const element = { label: "first", count: 1 };
  const distinct = [element, { ...element, count: 2 }];
  globalThis.fetch = async () => Response.json(distinct);
  assert.deepEqual(await client.requests.setAnswer({}), { ok: true, value: distinct });
  globalThis.fetch = async () => Response.json([element, { count: 1, label: "first" }]);
  assert.deepEqual(await client.requests.setAnswer({}), invalid);

  for (const value of [{ active: true }, { active: true, note: null },
    { active: true, note: "hello", extra: { text: "new field" } }]) {
    globalThis.fetch = async () => Response.json(value);
    assert.deepEqual(await client.requests.beginSession({ subject: user }), { ok: true, value });
  }
  for (const body of [{ active: true, note: 1 }, { token: [] }]) {
    globalThis.fetch = async () => Response.json(body);
    assert.deepEqual(await client.requests.beginSession({ subject: user }), invalid);
  }

  for (const metadata of [{ committed: "true" }, { committed: false }, { trace: 5 }, { at: null }]) {
    globalThis.fetch = async () => Response.json(
      { error: "PostMissing", ...metadata }, { status: 404 },
    );
    assert.deepEqual(await client.requests.readPost({ post }), invalidResponse(404));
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
