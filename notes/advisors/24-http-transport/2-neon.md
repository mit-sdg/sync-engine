### 1. Server stack & TLS
- **Pick:** **(A) `hyper` 1.x on `tokio`** (minimal features: `rt-multi-thread`, `net`, `time`, `signal`, `sync`), plus `http-body-util` and `hyper-util`. **Terminate TLS at a reverse proxy.**
- **Why:** Our router is a static table of `POST <base><address>` plus two `GET` health routes, so `axum` (B) adds `tower`/`matchit`/extractor machinery we do not need. `tiny_http` (C) is vulnerable to slow-client thread exhaustion and awkward for graceful drain/timeouts; hand-rolling HTTP/1.1 (D) invites request-smuggling and chunking bugs. `hyper` 1.x is fast, battle-tested, and keeps `tokio` strictly inside the HTTP crate (zero async in core). Terminating TLS at a reverse proxy avoids pulling in `rustls`/crypto/cert-reload dependencies.
- **Main risk:** `hyper` 1.x requires ~150 lines of explicit accept-loop/body-limit/shutdown glue, and proxy-terminated TLS means misconfigured deployments can accidentally serve plain HTTP or mismatch `Secure` cookies unless documented and enforced at the proxy.

### 2. Reaching the one writer (`now`, `seed`, `entropy`)
- **Pick:** **(A) One dedicated OS thread owning `App`**, fed by a bounded channel with oneshot reply channels; it sends the reply first, then runs `app.run_after(now, seed)` (and wakes via `recv_timeout` when scheduled `after` work is due during idle periods).
  - **Production inputs:** `entropy` from OS CSPRNG (`getrandom`, tiny single-purpose dep); `now` from `SystemTime::now()` in Unix ms clamped monotonically (`max(last_now, wall_ms)`) on the writer thread so NTP backward jumps never regress engine time; `seed` from a fast PRNG seeded by `getrandom` (or directly from `getrandom`) per flow—never derived from `now`.
- **Why:** Avoids blocking async worker threads on a `Mutex<App>` (B), needs no `Sync` on `App`, preserves hot CPU cache locality for the in-memory store, gives natural backpressure via bounded queue depth, and lets `run_after` run after the HTTP answer is already handed off to the socket.
- **Main risk:** Single-writer head-of-line blocking if a heavy flow or large `run_after` batch stalls the queue; also, if an HTTP handler times out waiting on a reply after the writer starts executing a flow, the write still commits even though the client receives 504.

### 3. Identity text
- **Pick:** **(B) A URL-safe separator—specifically `~` (`Posting.Posts~17`)**—as the single canonical wire format across all transports.
- **Why:** `/` breaks frontend path segments (`/t/${id}`), and percent-encoded `%2F` (A) is routinely rejected or pre-decoded by reverse proxies and Next.js routers. Opaque HTTP-only tokens (C) split wire spellings across transports and logs for no security benefit (IDs are sequential). Short prefixes like `post_17` (D) collide across concepts or multiple instances. `~` is RFC 3986 unreserved, never collides with `.` in `Concept.Set` or hyphens in instance names, and splits cleanly with `rsplit_once('~')`.
- **Main risk:** Existing recorded fixtures containing `/` need a mechanical separator update (or normalization in the replay harness), and raw URLs still expose stable `Concept.Set` origin names.

### 4. Times
- **Pick:** **(A) Integer milliseconds.**
- **Why:** Already decided for the wire, needs zero date-parsing/formatting crates, avoids timezone/fractional-second ambiguity, fits JS `Number` safely for ~285,000 years, and avoids a huge hidden trap in (B)/(C): `Value` has `integer` and `string` (no `Timestamp` variant), so converting timestamps at the HTTP edge would force full schema-directed walking of every JSON request and response.
- **Main risk:** Slightly less readable in raw curl/logs than ISO strings, and a client accidentally passing Unix seconds instead of milliseconds silently decodes as a 1970 date (mitigated in TS with a branded `TimestampMs` type).

### 5. Errors over HTTP
- **Pick:** **(B) Convention-based statuses with the exact code as written (`PostNotFound`)**, plus an optional per-app status override map for exceptions (e.g., `429`). **Do not distinguish `CommittedError` from `Failed` on the HTTP wire** (log it server-side only).
  - Statuses: `BadInput` → 400, `Unauthorized` → 401, `Forbidden` → 403, `*NotFound` → 404, `Faulted` → 500 with `{ "error": "InternalError", "traceId": "..." }`, all other domain codes → 409.
- **Why:** Eliminates commons’ 100-entry hand-maintained error table (A) where a forgotten code turns into a 500, and preserves `401`/`403`/`404` semantics that all-422 (C) loses. Keeping exact PascalCase matches `.concept`, `.composition`, Rust, and TS with zero case-conversion bugs. `CommittedError` (e.g., recording a failed login attempt while returning `Unauthorized`) is an internal transaction detail—exposing it on the wire leaks server internals and adds nothing useful to UI clients.
- **Main risk:** Suffix matching (`*NotFound`) is slightly conventional (a code named `MissingPost` lands on 409 unless overridden), and exposing domain code names means composition authors must treat error names as part of the public API.

### 6. Sessions & transport configuration
- **Pick:** **(A) Cookie binding configured on the transport** (`HttpOnly`, `Secure`, `__Host-`, `SameSite=Strict` or `None` for cross-origin credentials; moves token+expiry out of login’s JSON answer into `Set-Cookie`, injects session from cookie into the `Value` input, clears on logout and `Unauthorized`).
  - **Where config lives:** A **Rust builder in the app’s library crate** (e.g., `forum::http_config()`) for API-shape config (base path, cookie bindings, status overrides)—validated against the registry and shared by both `serve.rs` and `client.ts` generation—while **deployment settings** (bind address, CORS origins, timeouts, dev-only non-Secure cookie toggle) come from env/CLI args in `serve.rs`.
- **Why:** `HttpOnly` cookies protect browser sessions from XSS (unlike Bearer tokens in `localStorage` or JSON bodies). Putting API-shape config in the app library avoids a config-file parser dependency *and* lets both the server and `client.ts` emitter read one Rust source of truth; putting it only in `serve.rs` `main` would hide cookie-bound inputs from `client.ts` generation.
- **Main risk:** Cookie sessions require strict CSRF/Origin enforcement (and a careful local-dev story for plain HTTP without accidentally weakening production cookies); field names in login/logout cookie bindings can drift from compositions unless validated against the registry at test/startup time.

### 7. TypeScript
- **Pick:** **(A) Emit one self-contained, zero-dependency `client.ts` per app, tracked as a snapshot.**
- **Why:** Keeps inputs (with cookie-bound fields stripped), outputs, branded identity types, classification unions, absent-vs-`null` optionality, and exact per-request error unions permanently in sync with the checked model and HTTP config, with zero npm package maintenance (B) or lossy third-party OpenAPI toolchains (C).
- **Main risk:** Subtle TS emitter edge cases (reserved JS words as field names, `exactOptionalPropertyTypes` for absent vs `null`, branded ID casts when reading Next.js route params)—largely caught by running `tsc --noEmit --strict` in tests.

### 8. Commons’ frontend
- **Pick:** **(A) Native wire only; adapt commons’ frontend in its single `api.ts` file.**
- **Why:** Adopting commons’ legacy conventions natively (C) permanently burdens the new engine with a 100-code table and date strings. Adding a "commons profile" to the Rust HTTP transport (B) would force building schema-directed timestamp-to-RFC-3339 conversion and error-category translation into Rust solely for one legacy client—when commons already funnels all API calls through one `api.ts` file.
- **Main risk:** Running an A/B comparison against the old TS backend requires maintaining a small adapter branch in commons’ `api.ts`, and any frontend component outside `api.ts` that calls string methods directly on dates or switches on legacy category strings will need minor cleanup.

### 9. Crate and binary
- **Pick:** Name the crate **`transport-http`**, and give each app a small binary at **`example-apps/<app>/src/bin/serve.rs`** gated behind an optional Cargo feature (e.g., `required-features = ["serve"]`).
- **Why:** `http` clashes directly with the `http` crate used by `hyper`; `web` is vague; `serving` sounds like a concept name. `transport-http` matches the engine’s vocabulary and leaves room for future transports (`transport-cli`, etc.). Gating `serve.rs` with `required-features` keeps `forum`’s core library and `cargo test -p forum` fast and free of `tokio`/`hyper`.
- **Main risk:** Minor ergonomics of Cargo’s hyphen/underscore name (`transport_http`) and remembering `--features serve` when running the binary.

### 10. First version’s scope & testing
- **Must-haves for v1:**
  - **Security/correctness:** body limit (1 MB), strict `Origin` check (403 on disallowed `Origin`) + requiring `Content-Type: application/json`, exact-origin CORS (`OPTIONS` preflight + `Vary: Origin`), `Cache-Control: private, no-store` on private/POST answers.
  - **Operability:** fault `traceId` in 500 responses and logs, minimal structured request logs (JSON or key=value to stderr, optional correlation ID—no heavy tracing framework), `/health/live` and `/health/ready`, request timeout, graceful shutdown (draining in-flight requests and pending `run_after`).
- **Defer:** **Rate limiting**—handle at the reverse proxy first; in-process rate limiting adds state eviction and trusted-proxy IP-header complexity without immediate payoff.
- **Testing:**
  1. Replay all **411 forum fixture steps over real HTTP** (`127.0.0.1:0`), verifying JSON, status codes, cookies, and `run_after`.
  2. Focused HTTP integration tests for transport policy: 413 body limit, 400 `BadInput` on malformed JSON, 403 disallowed `Origin`, CORS preflight, cookie issue/inject/clear-on-logout/clear-on-401, 500 `traceId` on fault, health endpoints, timeout/queue-full, and graceful shutdown.
  3. Snapshot test on generated `client.ts` plus a CI/test check running `tsc --noEmit --strict` over `client.ts` and a small `client_usage.ts` (including `@ts-expect-error` checks on branded IDs and stripped cookie inputs).
- **Main risk:** Pulling in a heavy logging/observability stack prematurely, or making `cargo test` fail on developer machines without `tsc` installed (keep the `tsc` test gated or skip cleanly when unavailable locally while enforcing it in CI).

---

### One thing I would decide differently from every option given

Split transport configuration into two distinct layers—**API-contract config** (base path, cookie bindings, status overrides) as a pure Rust builder in the app’s *library* crate so both `serve.rs` and `client.ts` codegen share one validated source of truth with zero config-file parser dependencies, and **deployment config** (bind address, CORS origins, body limit, timeouts, dev-only non-Secure cookies) as runtime env/CLI flags in `serve.rs`.
