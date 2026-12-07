# Advisor answer, round 24: the HTTP transport and TypeScript types

## 1. Server stack

**Pick: A, `hyper` 1.x with `hyper-util` on `tokio`, without `axum`. TLS terminates at a reverse proxy.**

- **Why:** Routing is an exact-match lookup in the registry, and the core is synchronous. Axum's router, extractors and tower layers would add dependencies that solve problems we don't have. Hyper gives correct HTTP/1.1 parsing, keep-alive, and limits on header and body reads. A hand-written server (D) would carry request-smuggling and slow-client bugs. `tiny_http` (C) is thinly maintained, with weak timeout and keep-alive control. Async stays inside this one crate. Use a small `tokio` feature set (`rt-multi-thread` or `current_thread`, `net`, `signal`, `time`).
- **TLS at a proxy** (Caddy or nginx) means no `rustls` and no certificate handling in process.
- **Main risk:** the size of the `tokio` dependency tree, and async code leaking out of the transport crate. The `App` must never be touched from async code; see question 2.
- **Local development:** browsers accept `Secure` and `__Host-` cookies on `http://localhost`, so local development works without TLS.

## 2. Reaching the one writer

**Pick: A, one writer thread that owns the `App`.**

- **How it works:**
  - Handlers send `(address, input, reply_sender)` over a bounded channel.
  - The writer runs the flow, sends the reply, then calls `run_after` before taking the next request.
  - When the queue is full, the handler answers 503 at once instead of queueing without limit.
- **Why not B (`Mutex<App>`):** it blocks async worker threads, brings mutex poisoning, and leaves no clear owner for `run_after`. A single writer thread is also where batched commits will go once persistence arrives.
- **Where `now` comes from:** the writer reads `SystemTime` in milliseconds and clamps it so it never goes backwards: `now = max(now, last + 0)`.
- **Where `seed` comes from:** the writer draws it per flow from the OS random source. Include `run_after` flows.
- **Where entropy comes from:** the OS, through the small `getrandom` crate. Its reason: std has no public interface to the OS random source.
- **Logging:** record `now` and `seed` with each trace, so that a fault can be replayed exactly.
- **Main risk:** one slow flow stalls every client. Apply timeouts only while a request is still queued. Once a flow has been taken from the queue it runs to completion even if the client has gone, because a commit can't be half-cancelled.

## 3. Identity text in URLs

**Pick: B, with `~` as the separator (`Posting.Posts~17`). Change the one wire spelling everywhere, not only in the HTTP transport.**

- **Why this separator:** `~` is unreserved in URLs, and `encodeURIComponent` leaves it as is. It can't appear in an origin name, so splitting is unambiguous. The same text then works in answers, logs, fixtures and paths, and users can copy it between them.
- **Why not the others:**
  - A (keep `/`): `%2F` is decoded inconsistently by proxies and routers.
  - C (opaque token): adds state or cryptography to protect a property we already decided not to rely on (identities may be guessed).
  - D (`post_17`): needs a rule for deriving names, handling collisions, and handling renames.
- **Main risk:** the origin name still contains a dot. Some single-page-app history fallbacks (Vite's, for example) treat a final path segment with a dot as a static file. Next.js doesn't. Document this. If it proves to be a real problem, revisit how origin names are spelled, not the separator.

## 4. Times

**Pick: A, integer milliseconds.**

- **Why:** this is already decided for the wire, has no time-zone or parsing ambiguity, and `new Date(ms)` is trivial in JavaScript. In TypeScript, give it a branded type (`Millis`) so it can't be confused with a count.
- **Main risk:** JSON integers above 2^53 lose precision in JavaScript. The transport should refuse to encode any integer outside ±(2^53−1) and treat that as a fault, not send a corrupted value.

## 5. Errors over HTTP

**Pick: B (status by convention, the code itself shown), plus a small override table in the transport configuration.**

- **Body:** `{ "error": "PostNotFound" }`, spelled exactly as written, with no SCREAMING translation.
- **Why:** each request already declares its codes. A typed client can show a specific message for a code like `ItemAlreadyPinned`, which a category can't. Commons' table of about 100 codes is upkeep that throws information away.
- **What a client may learn is the composition's decision.** For example, a composition that wants to avoid revealing which usernames exist answers one code. The transport shouldn't second-guess it.
- **The override table** covers exceptions, such as a code that should be 404 without ending in `NotFound`, or a 429.
- **Faults:** 500 with `{ "error": "Fault", "trace": "<id>" }`.
- **`BadInput`:** worth adding `"at": "/title"` (where decoding failed). It costs little and helps developers.
- **Committed errors:** yes, they must be distinguishable. Use the same status with `"committed": true` in the body. A client mustn't blindly retry something whose writes were kept.
- **Main risk:** the `…NotFound` suffix rule is naming magic. Keep it the only suffix rule.

## 6. Sessions, and where transport configuration lives

**Pick: A (cookie binding) for version one. Add a `Bearer` header later, when a non-browser client needs it.**

- **Cookie settings:** `__Host-`, `HttpOnly`, `Secure`, `SameSite=Strict` by default. Origin protection is required alongside it.
- **Configuration:** a Rust builder in the app's `serve.rs`. Example: `.session_cookie(input: "session", issued_by: "login", token: "token", expires: "expiresAt")`.
  - It is typed and needs no parser dependency.
  - At startup, validate every name against the registry. A mismatch is an error value and the server refuses to start.
- **Main risk:** question 7 needs this configuration to generate the client, so the build step can't see it if it lives only in `main`. See the closing line for how I'd resolve that.

## 7. TypeScript

**Pick: A, one self-contained `client.ts` with no dependencies, tracked as a snapshot.**

- **Contents:**
  - cookie-bound inputs removed;
  - each request's error codes as a union;
  - a branded string type per identity kind;
  - classification values as string unions;
  - a fetch client of roughly 100 lines.
- **Why not B or C:** B leaves the client hand-written and free to drift from the types. C (OpenAPI) pulls in others' toolchains and loses branded identities.
- **Main risk:** an absent key versus `null`. Map optional to `field?: T` and nullable to `T | null`, keep the two separate, and type-check with `exactOptionalPropertyTypes`.

## 8. Commons' frontend

**Pick: A, the native wire only.**

- **Why:** a commons profile (B) is a second wire to maintain and test forever, and commons isn't the design model.
- **Adapting commons' frontend is cheap:**
  - Its `api.ts` is already the single adapter.
  - `new Date(x)` accepts milliseconds as well as strings.
  - Identities with `~` work in its page paths unchanged.
- **Main risk:** comparing a feature built in both waits for that `api.ts` adaptation, which should take about a day.

## 9. Crate and binary

**Pick: `transport-http`, and a `src/bin/serve.rs` of about 20 lines per app.**

- **Why not the others:**
  - `http` clashes with the `http` crate, which hyper depends on.
  - `serving` reads like a concept name, since concepts are named with gerunds (Posting, Hosting).
  - `web` is vague.
- `transport-http` also leaves room for a future `transport-cli`.
- **Main risk:** each app's `serve.rs` grows its own setup code. Keep the builder doing everything so each `serve.rs` stays a few lines.

## 10. Scope of the first version, and testing

**Must-haves:**

- body limit (413);
- origin protection, since we use cookies;
- `Cache-Control: no-store` on every API answer (simpler than deciding which answers are private);
- fault trace ids in 500 answers and in logs;
- `/health/live` and `/health/ready`;
- header and body read timeouts (against slow clients; this is not a flow timeout);
- graceful shutdown: stop accepting, drain the queue, finish `run_after`;
- one log line per request to stderr (address, status, code, duration, trace), with no `tracing` crate;
- CORS with exact origins, only if the frontend runs on another origin in development; it is small either way.

**Defer:** rate limiting (leave it to the proxy) and a correlation-id header.

**Tests:**

- Replay the 411 fixture steps over real HTTP on `127.0.0.1:0`, using hyper's client, which is already a dependency.
- Add policy tests:
  - cookie flags on login, logout and `Unauthorized`;
  - 403 for a disallowed `Origin`;
  - 413 for an oversized body;
  - 400 `BadInput` for malformed JSON and for duplicate keys;
  - 503 when the queue is full.
- Type-check `client.ts` with `tsc` against a small usage file that includes `@ts-expect-error` cases (a wrong identity kind, an undeclared error code). Run this in a separate CI job that needs Node, so it fails loudly when it can't run instead of being silently skipped.

## One thing I'd decide differently from every option given

Keep the HTTP configuration as a Rust builder, and generate `client.ts` from that same builder plus type information carried in the registry, through a `serve -- client` command checked by a snapshot test. This keeps one source of truth and needs no config-file format. It does require the build to put request type information into the registry.
