# Advisory round 24: the HTTP transport and TypeScript types

You are one of three independent advisors on a Rust engine for concept design (the
"sync-engine"). Answer from this brief alone; it holds everything you need. Answer only; do not
read files, run commands, or edit anything.

## Where things stand

- An app is concepts (each independent, written in `.concept` files) connected by compositions
  (`.composition` files: requests, reactions, views). The build generates Rust: an `App` with one
  typed method per request and a **registry** for transports: for each request its `name`, its
  `address` (from `at "/posts/edit"`, otherwise its name), the error codes it can answer, and
  `run(&mut App, now: u64, seed: u64, input: &Value) -> Reply<Value, Code>`.
- `Value` is the engine's wire value: null, bool, integer, decimal (as text), string, list,
  object (ordered pairs). Inputs distinguish an absent key from `null`. JSON text to `Value` and
  back is the transport's job.
- `Reply` is `Answered(value)`, `Failed(code)` (rolled back), `CommittedError(code)` (writes
  kept, an error answered; a composition's `commit error X`), or `Faulted(trace_id)` (a bug: the
  flow rolled back; the trace is kept in the app). Malformed input answers the code `BadInput`.
  Codes are names such as `PostNotFound`, `Forbidden`, `Unauthorized`, `ItemAlreadyPinned`.
- **Requests are transport-neutral** (decided): a request is shorthand for a built-in Requesting
  concept; `at "address"` is whatever transports use; each transport maps error codes (to HTTP
  statuses, exit codes, …); transports are configured outside the language.
- The engine is synchronous and has **one writer**: an `App` runs one flow at a time
  (`&mut self`). Each flow takes the time `now` (u64 milliseconds) and a `seed`; secure
  randomness comes from an entropy source given at start. After a request commits, pending
  `after` runs are executed with `app.run_after(now, seed)` (the transport calls it after sending
  the answer). Everything is in memory for now; persistence comes later. No I/O in the core.
- **Identities on the wire** (decided earlier): text with a stable origin name and a number,
  `"Posting.Posts/17"`; decoding checks the kind (which origins a field accepts), never
  membership; identities are sequential, so no permission may depend on one being unguessable.
- **Times** encode as integers (milliseconds).
- Project rules: plain, synchronous Rust where possible; few dependencies, each with a written
  reason; one public entry point per crate; deterministic output; errors are values; nothing
  panics. Priorities: it must build and be correct; then performance; then minimal, clean,
  readable code.
- The acceptance test so far: commons' forum (a real course forum, TypeScript) was ported;
  commons' recorded wire fixtures (411 request/response steps) replay in process through the
  registry and match on 410 (the last is a bug in commons' own fixture).

## How commons and the old TypeScript engine did HTTP (for reference)

- POST with a JSON body to `/api` + the request's path; answers are JSON; errors are
  `{ "error": "CODE" }` with an HTTP status.
- **Public error categories:** the HTTP layer maps each domain code to one of `INVALID_REQUEST`
  (400), `UNAUTHORIZED` (401), `FORBIDDEN` (403), `NOT_FOUND` (404), `CONFLICT` (409); an
  unmapped code becomes `INTERNAL_ERROR` (500). Commons keeps a hand-written table of about 100
  codes for this. The generated client types list only the public categories per request.
- **Sessions in a cookie:** a policy binds the request input `session` to a cookie; on the
  issuing request (login) the handler moves the token and expiry from the answer into the
  cookie; logout clears it; `UNAUTHORIZED` clears it. Cookies are always `HttpOnly` and `Secure`,
  named with the `__Host-` prefix, `SameSite=Strict` (or `None` when a cross-origin frontend sends
  credentials). Generated client types drop cookie-bound inputs.
- **Other policy:** a base path; a request body limit (1 MB); CORS with exact origins;
  request-origin protection (a present, disallowed `Origin` header gets 403); `Cache-Control:
  private, no-store` on private answers; health endpoints (`GET /health/live`, `/health/ready`);
  an optional correlation id header.
- **Generated TypeScript:** per request path, the input, output, and error types; a small typed
  fetch client (`client.posts.edit({ … })`).
- Commons' frontend (Next.js) calls the API through one file (`api.ts`); it shows a message per
  public error category; it puts identities into page paths (`/u/${user}`, `/t/${conversation}`)
  and formats dates from the answers.

## The questions

1. **Server stack.** (A) `hyper` 1.x on `tokio`; (B) `axum` on `hyper`/`tokio`; (C) `tiny_http`
   (synchronous, small); (D) a hand-written HTTP/1.1 server on `std` only. TLS: terminate at a
   reverse proxy, or in process?
2. **Reaching the one writer.** (A) one thread owns the `App`; handlers send it requests over a
   bounded channel and wait for the reply; it calls `run_after` between requests; (B) a
   `Mutex<App>` shared by handler threads; (C) something else. Where do `now`, `seed`, and
   entropy come from in production?
3. **Identity text.** `"Posting.Posts/17"` has a `/`, which breaks a URL path segment where
   frontends put ids. (A) keep it; clients percent-encode; (B) a URL-safe separator
   (`Posting.Posts.17`, `Posting.Posts~17`); (C) the HTTP transport maps identities to an opaque
   URL-safe token; (D) short per-kind prefixes (`post_17`), derived from the stable origin name.
4. **Times.** (A) integer milliseconds; (B) RFC 3339 strings; (C) accept both, answer one.
5. **Errors over HTTP.** Body `{ "error": "<code>" }`. Statuses: (A) a per-app table mapping
   codes to public categories (as commons; unmapped become 500); (B) a convention: `BadInput` 400,
   `Unauthorized` 401, `Forbidden` 403, a code ending in `NotFound` 404, a fault 500 (with the
   trace id), every other code 409, and the code itself is shown (each request's codes are
   declared by its composition and listed in its flow tree); (C) every domain code 422. Also:
   spelling (`PostNotFound` as written, or `POST_NOT_FOUND`), and whether a `CommittedError`
   must be distinguishable from a `Failed` one (the writes were kept).
6. **Sessions.** (A) cookie binding as above, configured on the transport; (B) an
   `Authorization: Bearer` header bound to the input; (C) the body only. Where is transport
   configuration written: Rust code in the app's server `main` (a builder), a small config file,
   or something else (not in compositions, which stay transport-neutral)?
7. **TypeScript.** (A) the build emits one self-contained `client.ts` per app (types and a small
   fetch client, no npm dependencies), from the checked model and the HTTP configuration
   (cookie-bound inputs removed, each request's error codes, a branded string type per identity
   kind, classification values as string unions, optional fields), tracked as a snapshot;
   (B) types only, with a hand-written client package; (C) an OpenAPI document, clients generated
   by others' tools.
8. **Commons' frontend.** (A) the native wire only; commons' frontend would be adapted later
   (one `api.ts`); (B) a "commons profile" at the edge (base path, cookie name, SCREAMING error
   categories, date strings) so commons' frontend runs unchanged against the new forum (useful
   for comparing a feature built in both); (C) adopt commons' conventions as the native wire.
9. **Crate and binary.** A new crate for the HTTP transport: name it `http` (clashes with the
   well-known `http` crate if that is a dependency), `serving`, `web`, or `transport-http`? Each
   app gets a small binary (`example-apps/forum/src/bin/serve.rs`)?
10. **The first version's scope.** Which of these are must-haves: health endpoints, body limit,
    origin protection, CORS, cache headers, fault trace ids in 500 answers and logs, structured
    request logs, graceful shutdown, a request timeout, rate limiting? How should it be tested
    (for example: the 411 fixture steps replayed over real HTTP, and the generated `client.ts`
    type-checked by `tsc` in a test)?

## What we ask

For each question: your pick (or a better option), why, and the main risk. Keep the priorities
in mind (buildability, then performance, then minimal clean code; few dependencies). Then one
line: anything you would decide differently from every option given.
