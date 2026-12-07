### 1. Pick, why, and main risk

**Pick: C (GET by opt-in in the app’s API-contract builder, verified by the build; `POST` still works for every request).**

**Why:**
- **First, why POST-only (A) is the right default:** JSON handles nested rows, lists, and absent-versus-`null` with one unambiguous codec, avoids proxy/browser URL length limits, keeps sensitive inputs (search queries, emails, verification tokens) out of proxy/CDN access logs and browser history, and prevents a harmless refactor (e.g., `getThread` starting to record `Tracking.markRead`) from breaking the HTTP method.
- **Why opt-in GET (C) is the elegant way to allow GET:** When an app genuinely wants `GET` (HTTP/CDN caching for public reads, safe intermediary retries, Next.js `GET` fetch deduplication, easy `curl`/browser inspection), declaring those endpoints explicitly in `http_config()` and having the build/startup check prove `!may_write` and query-string-compatible inputs gives all the benefits of `GET` without the traps of automatic derivation (B):
  - Sensitive read-only endpoints stay `POST`-only instead of silently leaking inputs into URLs.
  - If a `GET` endpoint later gains a write or a nested row input, validation **fails loudly** instead of silently dropping `GET` for external callers.
  - Keeping `POST` working for every request preserves 100% compatibility with existing JSON/POST fixtures and tools.
- **Why not D or E:** Putting HTTP methods or path templates into `.composition` breaks transport neutrality and bloats the language; inferring `PUT`/`PATCH`/`DELETE` from names is brittle and misleads HTTP proxies about idempotency.

**Main risk:** Maintaining a second input codec (query-string decoding in Rust and encoding in `client.ts`) and manually listing `GET` routes in `http_config()`—if an app opts in too many endpoints with unbounded text or list inputs, clients can still hit proxy URL length limits (~2–8 KB).

---

### 2. If GET is allowed

- **Query-string spelling** (`application/x-www-form-urlencoded`, decoding `+` as space; unknown keys and duplicate scalar keys return `400 BadInput`):
  - **Identities:** canonical wire text (`post=Posting.Posts~17`), percent-decoded normally.
  - **Integers:** strict base-10 ASCII (`limit=20`, no whitespace/leading `+`).
  - **Booleans:** strictly `true` or `false` (reject `1`/`0`/empty with `BadInput`).
  - **Text:** percent-decoded UTF-8 (`q=hello+world`).
  - **Times:** base-10 integer milliseconds (`since=1733612345000`), matching JSON.
  - **Classification values:** exact declared spelling (`sort=Newest`).
  - **Lists and sets:** repeated keys (`tag=rust&tag=http`), never comma-separated (text may contain commas). For a non-optional list/set, no key means empty `[]`; for an optional list/set, disallow `GET` if empty `[]` must be distinguished from absent.
  - **Optional inputs and `null`:** omit the key when an optional input is absent. Do **not** invent a `"null"` sentinel (it collides with text `"null"`). Any request whose input shape has a tri-state `absent | null | value` (or nested rows) is rejected from `GET` at validation time and stays `POST`-only.
- **Generated `client.ts`:** Calls `GET` for opted-in `GET` requests (building the query with `URLSearchParams`, omitting `undefined` optional fields, repeating keys for lists/sets, sending no body and no `Content-Type`), and calls `POST` with JSON for everything else. (If a `GET` request’s serialized query exceeds a safe threshold like 2 KB, `client.ts` can safely fall back to `POST`, since `POST` always works.)
- **Caching:**
  - **Now (v1):** Keep `Cache-Control: private, no-store` everywhere.
  - **Later:** Allow `http_config()` to attach `Cache-Control: public, max-age=N` (or `stale-while-revalidate`) **only** to `GET` requests the registry proves take **no `session` input** (validated automatically so authenticated data can never be marked `public`). Defer `ETag` until measurements justify it—body-hashing `ETag` only saves bandwidth (not writer-thread CPU), and real skip-work `ETag` needs store-revision tracking in the engine.

---

### 3. Other HTTP methods, path parameters, and transport neutrality

- **`OPTIONS`:** **Yes, now** (required for CORS preflight).
- **`HEAD`:** Defer on API endpoints until caching/`ETag` exists (returning `405`); optionally allow on `/health/live` and `/health/ready` (~5 lines) since load balancers sometimes probe with `HEAD`.
- **`PUT`, `PATCH`, `DELETE`:** **No.** Concept actions are domain operations (`trashPost`, `lockThread`, `vote`), not CRUD replacements, and the build does not prove idempotency—labeling non-idempotent mutations `PUT` or `DELETE` invites unsafe proxy retries. `POST` is the honest method.
- **Path parameters (`/posts/{post}`):** **No.** Keeps routing a flat static map, avoids splitting inputs across path/query/body, and keeps `at "/posts/get"` an opaque address usable by non-HTTP transports.
- **Keeping the language transport-neutral:** `.concept` and `.composition` files stay free of HTTP verbs, path templates, status codes, cookies, and cache headers. The generated registry exposes only semantic facts (`name`, opaque `address`, typed input/answer shapes, error codes, `may_write: bool`); all HTTP bindings live strictly in the app’s `http_config()` builder in `transport-http`, validated against those registry facts.

---

### 4. One thing I would decide differently from every option given

Restrict `GET` opt-in exclusively to **session-free (public)** read requests paired with an explicit `Cache-Control` policy, keeping all authenticated reads on `POST` so cookies and private query inputs never travel on `GET` and the second input encoding only exists where HTTP caching and direct linkability actually pay for it.
