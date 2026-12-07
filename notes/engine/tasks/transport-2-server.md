# Task: transport step 2, the `transport-http` crate

Plan: `notes/engine/07-http-transport.md` (approved; read it all, including
"Methods": `POST` only). Step 1 made the registry an engine type
(`engine::Request<A>` with input and answer shapes and `writes`) behind a
small trait the generated `App` implements; build on that trait only, never
on an app's generated names.

The lead designer's bar for this crate: **stable, minimal, and very
robust.** Prefer less code that is obviously right; every behavior below
gets a test; nothing panics; no input from the network can hang, crash, or
corrupt the app.

## The public surface (one entry point)

- `Contract` (a builder, written in the app's library): the base path; the
  session cookie binding (the input it fills, the request that issues it and
  the answer fields holding the token and its expiry, the requests that
  clear it); status overrides by code. `Contract::check` validates it
  against the app's registry (names, input and answer fields) and returns an
  error value listing every mismatch.
- `Settings` (deployment, filled by the app's `serve.rs` from environment
  variables or flags): bind address, the public origin and allowed origins,
  whether a cross-origin frontend sends credentials, the body limit (default
  1 MB), the queue size, header and body read timeouts. Clock and seed
  sources are replaceable so tests are deterministic.
- `serve(start, contract, settings, shutdown)`: `start` builds the app on
  the writer thread (so the app need not be `Send`); returns when shut down.

## Behavior

- **Writer thread** owns the app; handlers decode, then send `(request,
  input, reply sender)` over a bounded channel; a full queue answers 503 at
  once. The writer runs the flow, sends the reply, then `run_after`, then the
  next request. `now`: wall-clock milliseconds, never going backwards;
  `seed`: per flow (after runs included) from the OS (`getrandom`); the
  app's entropy from the OS. If the writer thread dies (a bug), waiting and
  later requests answer 500, readiness turns false, and it is logged; the
  server never hangs.
- **Requests:** `POST <base path><address>` with `Content-Type:
  application/json` (otherwise 415); the body read with the limit enforced
  while streaming (413, chunked included); JSON to `Value` with duplicate
  keys, depth beyond a fixed limit, and integers beyond ±(2^53−1) rejected
  as `BadInput` (400). `OPTIONS` answers CORS preflight for configured
  origins; any other method on a known address answers 405 with `Allow:
  POST`; an unknown address 404 `{"error": "NotFound"}`.
- **Answers:** 200 with the JSON answer; errors `{"error": "<Code>"}` with
  the status by convention (`BadInput` 400, `Unauthorized` 401, `Forbidden`
  403, `…NotFound` 404, others 409, overrides from the contract) and
  `"committed": true` for a committed error; a fault 500 `{"error":
  "InternalError", "trace": "<id>"}`. An answer integer outside ±(2^53−1) is
  a fault. Every API answer: `Cache-Control: private, no-store`.
- **Sessions:** the bound input comes from the cookie (a value in the body
  is `BadInput`); the issuing request's token and expiry move from the
  answer into `Set-Cookie`; the clearing requests and any `Unauthorized`
  clear it. `__Host-` prefix, `HttpOnly`, `Secure`, `Path=/`,
  `SameSite=Strict` (`None` only when cross-origin credentials are
  configured).
- **Origin protection:** a present `Origin` not allowed answers 403; a
  missing one is allowed. **CORS** for configured origins only, with
  `Vary: Origin`.
- **Health:** `GET /health/live`; `GET /health/ready` (after startup, until
  shutdown begins).
- **Shutdown** on a signal or the `shutdown` future: stop accepting, answer
  what is queued, finish `run_after`, return.
- **Logs:** one line per request to stderr (method, path, status, code,
  duration, trace id); never bodies or cookies.

## Tests (against the Blog app from `crates/codegen-tests`, formerly `crates/examples`, as a dev-dependency)

Every bullet above, over real HTTP on `127.0.0.1:0` with hyper's client,
including: malformed and duplicate-key JSON; deep nesting; oversized and
chunked bodies; slow headers (timeout); the wrong content type; 405, 404,
415; cookie issue, injection, body value rejected, clear on logout and on
`Unauthorized`; disallowed `Origin`; CORS preflight; queue full (503); a
fault (500 with a trace that the app can read back); a committed error; a
read right after a request sees its `after` run's writes; a client that
disconnects after commit leaves the commit; shutdown drains. Also:
**random bytes and mutated valid bodies never panic** (a deterministic
generator in the test; no new dependency), and **a soak test**: many
concurrent clients with mixed requests, every request answered, the final
state what the answers say.

## Rules and done means

Follow `AGENTS.md` (`#![deny(clippy::unwrap_used, clippy::expect_used,
clippy::panic)]` in the crate). Dependencies exactly as the plan lists
(`hyper`, `hyper-util`, `http-body-util`, `tokio` with only `rt-multi-thread`,
`net`, `time`, `signal`, `sync`, `serde_json`, `getrandom`), each with its
reason in `Cargo.toml`. One job per module. Aim for about 1,000 lines of
source. Don't commit, push, or edit `notes/`. Workspace tests, clippy with
`-D warnings`, `fmt --check`, docs.

## Report back

The public surface as written, line counts by module, the test list, and
judgment calls.
