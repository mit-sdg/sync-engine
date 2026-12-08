import { accounts } from "./accounts.ts";

export type Side = "commons" | "rust";

const adapters = {
  commons: {
    base: "/api",
    cookie: "__Host-commons-session",
    forum: async () => "forum",
    identity: /^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/,
    date: (value: unknown) => typeof value === "string" && Number.isFinite(Date.parse(value)),
  },
  rust: {
    base: "/api",
    cookie: "__Host-forum",
    forum: async (api: Api) => (await api.call("/forum", {}, undefined, "forum")).value.forum,
    identity: /^[A-Za-z]+\.[A-Za-z]+~[1-9][0-9]*$/,
    date: (value: unknown) => Number.isSafeInteger(value),
  },
};

type Answer = Record<string, any>;
type Check = string | ((value: Answer) => boolean);

export class Api {
  readonly adapter;
  constructor(readonly side: Side, readonly origin: string, readonly commonsMain = false) {
    this.adapter = adapters[side];
  }

  async call(
    path: string,
    input: Record<string, unknown>,
    cookie: string | undefined,
    check: Check,
  ) {
    const headers = { "Content-Type": "application/json", Origin: this.origin };
    if (cookie) Object.assign(headers, { Cookie: cookie });
    const start = performance.now();
    const response = await fetch(this.origin + this.adapter.base + path, {
      method: "POST",
      headers,
      body: JSON.stringify(input),
      signal: AbortSignal.timeout(300_000),
      redirect: "error",
      proxy: "",
    });
    const value: Answer = await response.json();
    const ms = performance.now() - start;
    if (
      response.status !== 200 || !value || typeof value !== "object" ||
      Array.isArray(value) || "error" in value ||
      !(typeof check === "string" ? this.adapter.identity.test(value[check]) : check(value))
    ) {
      throw new Error(`${path}: HTTP ${response.status} after ${ms.toFixed(1)} ms ${JSON.stringify(value).slice(0, 500)}`);
    }
    return { value, ms, startedAt: start, headers: response.headers };
  }

  async login(index: number, expected: string) {
    const { username, password } = accounts[index];
    const result = await this.call("/auth/login", { username, password }, undefined, "user");
    const cookie = result.headers.getSetCookie().find(
      (entry) => entry.startsWith(this.adapter.cookie + "="),
    )?.split(";", 1)[0];
    if (!cookie || result.value.user !== expected) throw new Error(`unexpected login for ${username}`);
    return { cookie, ms: result.ms };
  }

  forum() {
    return this.adapter.forum(this);
  }
}
