# The HTTP transport and the TypeScript client

**Status: approved by the lead designer (2026-12-07).** Every
recommendation below passed advisor round 24
([../advisors/24-http-transport/](../advisors/24-http-transport/): Opus 5.5,
GPT-6.2 Astra, Gemini 4 Neon). Unanimous unless marked; where one advisor
differed, the dissent is given.

## What it is

A new crate, `transport-http`, serves an app's requests over HTTP: `POST`
with a JSON body to the request's address, a JSON answer back. It reads the
generated registry, so it works for any app without per-request code. The
build also emits a self-contained `client.ts` per app: typed requests,
answers, and error codes for a frontend, with no npm dependencies. The core
(`engine`, generated `app.rs`) stays synchronous and does no I/O; all
networking lives in `transport-http`.

## At a glance

| Question | Recommendation | Board |
|---|---|---|
| Server stack | `hyper` 1.x on `tokio` (small feature set); TLS at a reverse proxy | Opus, Neon; Astra preferred `axum` |
| Reaching the one writer | One thread owns the `App`; a bounded queue; 503 when full | Unanimous |
| Identity text | `Posting.Posts~17` everywhere (the engine's one spelling) | Unanimous |
| Times | Integer milliseconds | Unanimous |
| Errors | Status by convention, the code as written, a small override table | Unanimous |
| Committed errors | Same status, `"committed": true` in the body | Opus, Astra; Neon: log only |
| Sessions | An `HttpOnly` cookie bound to the `session` input | Unanimous |
| Configuration | API contract: a Rust builder in the app's library; deployment: env and flags in `serve.rs` | Opus, Neon (Astra: one config file) |
| TypeScript | One generated `client.ts` per app, a tracked snapshot, checked by `tsc --strict` | Unanimous |
| Commons' frontend | Native wire only; adapt commons' `api.ts` when needed | Unanimous |
| Crate and binary | `crates/transport-http`; `example-apps/forum/src/bin/serve.rs` | Unanimous |
| Methods | `POST` only; `OPTIONS` for CORS; 405 with `Allow` otherwise | The lead designer, after round 25 |

## The server and the one writer

- **Stack.** `hyper` 1.x with `hyper-util` and `http-body-util`, on a
  current-thread `tokio` runtime (`rt`, `macros`, `net`, `time`, `signal`,
  `sync`). Routing
  is an exact lookup of the path in the registry, so `axum`'s router,
  extractors, and middleware are not needed (Astra would have used `axum`
  for its body limits and responses; the others judged them not worth the
  dependencies). `tiny_http` and a hand-written server were rejected
  (slow-client and request-smuggling risks). TLS ends at a reverse proxy
  (Caddy or nginx): no `rustls` or certificates in process. Async code never
  leaves `transport-http`.
- **One writer.** A dedicated OS thread owns the `App`. Handlers read and
  limit the body, decode it, and send `(address, input, reply sender)` over
  a bounded channel; a full queue answers 503 at once. The writer runs the
  flow, hands the reply back, then runs `run_after` before taking the next
  request. A slow client never holds the writer: the handoff does not wait
  for the client to read. Once the writer takes a flow, it runs to the end
  even if the client has gone (a commit cannot be half-cancelled); a
  timeout applies only while a request is still queued.
- **`now`, `seed`, entropy.** `now` is the wall clock in milliseconds,
  clamped so it never goes backwards. `seed` is drawn per flow (`after` runs
  included) from the OS random source. Entropy for secrets comes from the OS
  through `getrandom` (std has no public interface to it). Each fault's
  trace records its `now` and `seed`, so the flow can be replayed.

## The wire

- **JSON.** `serde_json` turns JSON text into the engine's `Value` and back
  (it is already a test dependency). Duplicate keys in an object are
  `BadInput`. A request must send `Content-Type: application/json`.
- **Identities: `Posting.Posts~17`.** Today's `Posting.Posts/17` has a `/`,
  which breaks a URL path segment, and frontends put identities in page
  paths (commons' `/u/${user}`). `~` is unreserved in URLs, left alone by
  `encodeURIComponent`, and cannot appear in an origin name, so splitting at
  the last `~` is unambiguous. This changes the engine's one spelling, not
  only HTTP's, so answers, logs, fixtures, and post links all read the same.
  Nothing is stored yet, so no old spelling needs to keep decoding.
  Rejected: percent-encoding (proxies and routers decode `%2F`
  inconsistently), opaque tokens (state or cryptography for a property we
  decided not to rely on), short prefixes like `post_17` (collisions and
  renames). Known risk: the origin name has a dot, and some single-page-app
  history fallbacks treat a last path segment with a dot as a file (Vite's;
  not Next.js's).
- **Times: integer milliseconds,** as decided for the wire. TypeScript gets
  a branded `Millis` type.
- **Numbers JavaScript can hold exactly** (decided 2026-12-07, after the
  first review of `transport-http`): integers are JSON numbers within
  ±(2^53−1); **decimals are JSON strings** (`"12.50"`; a decimal input also
  accepts an integer), since a JSON number such as `9007199254740991.5`
  rounds in JavaScript. The engine's wire encoding checks this inside the
  flow, so an answer that cannot be represented faults and rolls back
  instead of committing. TypeScript gets a branded `Decimal` string.

## Methods

**`POST` only** (decided by the lead designer after advisor round 25,
[../advisors/25-http-methods/](../advisors/25-http-methods/)). One body
format carries every input (rows, lists, absent versus `null`) through one
decoder, and a client's method never depends on an analysis. `OPTIONS`
answers CORS preflight for configured origins; any other method on a known
address answers 405 with `Allow: POST`. If `GET` is wanted later, it is an
opt-in list in the API contract, checked by the build (a listed request
must not write, and must not issue or clear a cookie), carrying the input
as one JSON query parameter (`?input=…`) through the same decoder; the
build's "may write" fact is a check, never a trigger. No HTTP in the
language; no REST verbs or path templates.

## Errors

- **Body:** `{ "error": "PostNotFound" }`, the code exactly as written in
  the compositions (no `SCREAMING_SNAKE`).
- **Status by convention:** `BadInput` 400; `Unauthorized` 401;
  `Forbidden` 403; a code ending in `NotFound` 404 (the only suffix rule);
  every other code 409. A small override table in the API contract covers
  exceptions (a 404 not named `…NotFound`, a 429). Commons' hand-kept table
  of about 100 codes goes away: each request's codes are already declared by
  its composition and listed in its flow tree, and what a client may learn
  is the composition's decision.
- **Faults:** 500 with `{ "error": "InternalError", "trace": "<id>" }`; the
  same id in the log.
- **Committed errors** (`commit error X`, writes kept): the same status,
  with `"committed": true` in the body, so a client knows not to retry
  blindly (Opus, Astra). Neon would only log it, as an internal detail.
- **Optional:** `BadInput` may carry `"at": "/title"` (where decoding
  failed); cheap and useful to developers.
- **A transport failure after commit** (rendering the answer, issuing the
  cookie) answers 500 `{"error": "InternalError", "trace": …, "committed":
  true}`, so a client never retries a kept write blindly (decided
  2026-12-07, after review).
- **Status overrides** in the contract apply to application answers only;
  the transport's own rejections (403 origin, 404 unknown address, 405,
  413, 415) keep fixed statuses.

## Sessions

- **A cookie bound to the `session` input.** On requests that take
  `session`, the transport fills it from the cookie and rejects a value in
  the body. On the issuing request (login) it moves the token and its expiry
  from the answer into `Set-Cookie`; logout and any `Unauthorized` answer
  clear it. Cookies are always `HttpOnly`, `Secure`, `Path=/`, named
  `__Host-…`, and `SameSite=Strict`, or `None` only when a cross-origin
  frontend sends credentials. Browsers accept these on `http://localhost`,
  so local development needs no special mode.
- **Origin protection** comes with cookies: a present `Origin` header not on
  the allowlist gets 403.
- An `Authorization: Bearer` header for non-browser clients comes later,
  when one needs it.

## Configuration

Two layers (Neon's split, matching Opus's builder):

- **The API contract,** in the app's library as a Rust builder (for the
  forum, `forum::http()`): the base path, the session cookie binding (which
  input, which request issues it and from which answer fields, which clear
  it), and status overrides. Both `serve.rs` and the `client.ts` generator
  read it, so there is one source of truth and no config-file format. It is
  checked against the registry (request names, input and answer fields); a
  mismatch is an error value and the server refuses to start, and a test
  catches it before that. Astra preferred one small declarative file read by
  both; the others preferred no parser.
- **Deployment settings,** from environment variables or flags in
  `serve.rs`: the bind address, allowed origins (for origin protection and
  CORS), the body limit, the queue size, and read timeouts.

## The TypeScript client

- **One self-contained `client.ts` per app,** no npm dependencies: for each
  request, its input, answer, and error-code union, and a fetch client of
  about 100 lines (`client.posts.edit({ … })` or by address). Cookie-bound
  inputs are removed; issued cookie fields are removed from answers.
- **Types:** a branded string per identity kind (`PostingPostId`), the
  branded `Millis`, classification values as string unions, an absent key as
  `field?: T` and `null` as `T | null`, kept apart (`exactOptionalPropertyTypes`).
- **How it is made:** the build puts type information for each request into
  the registry (generated with `app.rs`); `transport-http` turns the
  registry plus the API contract into `client.ts`. A snapshot test in the
  app writes and checks it (`UPDATE_EXPECTED=1`, as the other snapshots).
- **Checked by `tsc --strict`** in a test, against a small usage file with
  `@ts-expect-error` cases (a wrong identity kind, an undeclared error code,
  a cookie-bound input passed by hand). The development VM has Node 24 and
  Bun; the test fails loudly when it cannot run, so it is never silently
  skipped in CI.

## Scope of the first version

- **Must-haves:** the body limit (413); origin protection; `Cache-Control:
  private, no-store` on every API answer; fault trace ids in 500 answers and
  logs; `GET /health/live` and `/health/ready` (ready follows startup and
  shutdown); header and body read timeouts against slow clients; graceful
  shutdown (stop accepting, drain the queue, finish `run_after`); one log
  line per request to stderr (address, status, code, duration, trace id;
  never bodies or cookies; no logging framework); CORS with exact origins
  and `Vary: Origin` when a frontend runs on another origin.
- **Deferred:** rate limiting and network timeouts beyond the read timeouts
  (the proxy's job), a correlation-id header, `Bearer` sessions, HTTP/2.

## Tests

- **The 411 commons fixture steps over real HTTP** on `127.0.0.1:0`, with
  cookies, statuses, and `run_after` (the known commons fixture bug stays an
  explicit difference).
- **Policy tests:** cookie flags on login, logout, and `Unauthorized`; a
  body value for a cookie-bound input rejected; 403 for a disallowed
  `Origin`; 413 for an oversized (and chunked) body; 400 `BadInput` for
  malformed JSON and duplicate keys; 503 when the queue is full; 500 with a
  trace id on a fault; the health endpoints; graceful shutdown; a request
  followed at once by a read sees the `after` run's writes; a client that
  disconnects after commit leaves the commit in place.
- **`client.ts`:** the snapshot, `tsc --strict` with the usage file, and the
  generated client run against a live server in one test.

## After the second review (decided 2026-12-07)

Two fresh reviewers read the whole transport; these follow from them:

- **A dead writer stops the server.** If the writer thread dies, the server
  stops accepting, answers what is waiting with 500, gives replies a short
  grace, and `serve` returns an error, so a supervisor restarts the
  process. Panic reports go through the bounded logger, never a blocking
  write.
- **The server bounds response writing itself:** a deadline for delivering
  an answer closes a connection whose reader stalls, so slow readers cannot
  hold every admission slot. The proxy guidance stays.
- **Decoded input has a budget** (a limit on the number of JSON values),
  not only the body's bytes; a missing or repeated `Host` header is 400;
  a contract path that a browser would rewrite (dot segments, encoded dots,
  backslashes) is a contract error.
- **Cookie clearing** happens only on a clearing request's success (or
  committed error): logout, a password change. Not on `Unauthorized`
  (revised after the third review: a late 401 from another tab deleted a
  fresh login's cookie; the cookie's `Max-Age` already ends with the
  session), and never on a failed attempt (a wrong old password keeps the
  session). The `Cookie` header is read as bytes; unrelated or malformed
  pairs are ignored.
- **Outcomes:** `"committed": true` when a write is known kept; otherwise
  nothing was committed (the engine commits a flow at its end, so a flow
  interrupted by a fault or a dead writer did not commit). Only the client
  can face an unknown outcome (a lost connection after sending, a malformed
  reply); the client's documentation says never to retry a write blindly
  then. (Amended with group commit: a committed write whose durability is
  unknown when the server stops gets a closed connection; see
  [09](09-group-commit-and-parallel-reads.md), "After the re-review".)
- **The generated client checks every successful answer** against the
  request's answer shape (from the same registry) and answers
  `InvalidResponse` if it does not match; malformed error envelopes are
  `InvalidResponse` too. Calls take an optional abort signal.
- **Faults kept by the app are capped** (the most recent ones), so a
  request that faults again and again cannot grow memory.

## After the third review (decided 2026-12-08)

- **Integers use plain spellings only** on the wire, both ways
  (`-?(0|[1-9][0-9]*)` within ±(2^53−1)); the client checks number tokens
  on the raw text, before `JSON.parse` can round them.
- **The client checks the declared fields of an answer and ignores unknown
  ones,** so a deploy that adds a field does not break open tabs; a reply
  that is not the server's envelope (a proxy's error page) is
  `InvalidResponse` with its HTTP status.
- **A panic in a connection task is logged and the server keeps serving**
  (the writer owns the app, so it cannot corrupt state); only a dead writer
  stops the server.
- **Configured origins must be canonical** (lowercase scheme and host, no
  default port); a non-canonical one is a startup error.
- `committed` appears only for requests that can write; failed `after` runs
  are kept like faults (the most recent ones); a 503 carries
  `Retry-After`.

## After the fourth review (decided 2026-12-08)

- **The client trusts the server's `committed` marker.** It does not carry
  per-route knowledge of which codes are always committed: the server sets
  the marker and its tests check it. The client does check what any reply
  must satisfy: HTTP 200 and a JSON content type for an answer, strict
  UTF-8, no duplicate field names, numbers as plain safe integers, sets
  without duplicates (decimals compared as the engine compares them).
- **Proxies keep idle upstream connections shorter than the server's header
  timeout** (which is also its idle timeout), so a pooled connection is
  never reused just as the server closes it. The forum README gives the
  setting for Caddy and nginx.
- A clearing request (logout) that answers `Unauthorized` also clears the
  cookie (a stale cookie after a restart); `HEAD` on the health endpoints
  answers as `GET` does.

## Dependencies (each with its reason)

| Crate | Where | Why |
|---|---|---|
| `hyper`, `hyper-util`, `http-body-util` | `transport-http` | Correct HTTP/1.1 parsing, keep-alive, and body limits; the server glue |
| `tokio` (rt, macros, net, time, signal, sync) | `transport-http` | The runtime `hyper` needs (a current-thread runtime); confined to this crate |
| `serde_json` | `transport-http` | JSON text to the engine's `Value` and back |
| `getrandom` | `transport-http` | OS randomness for entropy and seeds (std has none public) |

## What changes elsewhere

- **`engine`:** identity text uses `~`; the wire integer range check.
- **`codegen`:** per-request type information in the registry (input and
  answer shapes, identity kinds, optional and nullable fields, error codes).
- **The forum:** its API contract (`forum::http()`), `src/bin/serve.rs` (a
  few lines: read the deployment settings, start the app, serve), the
  `linkedPosts` computation's link syntax, the replay fixtures' identity
  spelling, and the HTTP replay and policy tests.
- **Commons' frontend** is not part of this milestone; its `api.ts` can be
  adapted later (errors by code, `~` identities, millisecond times).

## The plan

1. The engine's `~` spelling and integer range check, and codegen's type
   information in the registry (one worker).
2. `transport-http`: the server, the writer thread, the wire, errors,
   sessions, the API contract, and the policy tests (one worker).
3. `client.ts` generation and its `tsc` checks (with or after step 2).
4. The forum's contract, `serve.rs`, and the 411 steps over HTTP.
5. Two fresh reviewers (GPT), until they are happy.

## For the lead designer

- Approve the plan as a whole, or change any row above.
- Two rows were not unanimous: the server stack (`hyper` over `axum`) and
  `"committed": true` on committed errors.
