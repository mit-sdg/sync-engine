# The HTTP transport and the TypeScript client

`transport-http` serves a generated app's exposed requests over HTTP/1.1.
The app's registry provides the input and answer shapes, error codes, and
request functions. The same registry and HTTP contract generate a
self-contained `client.ts`.

## The server and the one writer

Hyper serves connections on a current-thread Tokio runtime. This leaves
the generated app and engine synchronous. TLS terminates at a reverse
proxy. The server limits admitted connections, request body bytes, and
the number of decoded JSON values. Header, body, and response write
deadlines bound the time spent on a slow connection. Keep the proxy's
upstream idle timeout shorter than the server's header timeout, which
also applies between requests. [Forum reverse proxy settings](../../example-apps/forum/README.md#reverse-proxy)

HTTP handlers submit work to bounded queues. One thread runs writes. A
pool of reader threads runs read-only requests with shared access to the
app. A full queue or a queue deadline reached before work starts returns
503. A flow that starts runs to completion if the client disconnects.
The writer hands off replies without waiting for the client to read them.

The application clock is in milliseconds and is clamped against earlier
readings and committed time. The server supplies OS randomness for write
seeds and secret entropy. Fault traces record the time and seed used by
the flow. The app keeps the 256 most recent traces.

The writer drains pending `after` runs before marking startup complete.
For fresh writes it drains the queue before registering the reply for
release. A reply waits for its watermark to become durable. A reader's
watermark is the committed sequence it read under shared access.
See [Answer release](09-group-commit-and-parallel-reads.md#answer-release).

A connection task failure is logged and other connections keep serving.
A failed app worker stops the server. During shutdown the server stops
accepting connections, signals drivers to stop claiming, and allows their
in-flight reports until the driver shutdown deadline. The writer drains
and finishes the journal. Connections then have a short grace period for
replies. Request logs go to stderr through a bounded handoff. They record
method, path, status, code, duration, and trace id. The logger can drop
lines under load, so a stalled sink does not block the writer.

## Methods

An exposed address takes `POST` with `Content-Type: application/json`.
All requests use the same body format, including read-only requests, so
rows, lists, omitted fields, and nulls go through one decoder. Routing
matches the path exactly.

A CORS preflight uses `OPTIONS` on an exposed route, with an allowed
origin and a requested method of `POST`. It returns 204 and allows
`Content-Type` and `Idempotency-Key`. Other methods on an exposed route
return 405 with `Allow: POST`. Unexposed paths return 404.

`GET` and `HEAD` on `/health/live` report liveness. The same methods on
`/health/ready` return 200 while the app is ready and 503 otherwise.
Responses include `Cache-Control: private, no-store` and `Vary: Origin`.

## The wire

The engine's JSON codec reads and writes wire values. It rejects duplicate
object keys and bounds the number of decoded values. Integers use plain
JSON numbers within ±(2^53−1), with no exponent or fractional part. Times
are nonnegative integer milliseconds. Decimals travel as strings such as
`"12.5"` to preserve precision. A decimal input can also take an integer.
Wire answer encoding checks the integer range inside the flow, so an
out-of-range answer faults before the write commits.

Identity strings use the form `Posting.Posts~17`. The separator `~`
is unreserved in URLs and cannot appear in an origin name, so the string
can occupy a path segment without escaping a separator.

## Errors

An application error uses the code from its composition, for example
`{"error":"PostNotFound"}`. The default status is 400 for `BadInput`, 401
for `Unauthorized`, 403 for `Forbidden`, 404 for a code ending in
`NotFound`, and 409 for other application codes. Contract overrides set
the status of individual application codes. Transport rejections keep
their own statuses, including 400 for a malformed JSON body or a missing
or repeated HTTP/1.1 `Host`, 403 for a disallowed origin, 413 for a body
above the byte limit, and 415 for an unsupported content type. The server
accepts a lone `chunked` transfer coding. JSON values above the decoding
budget give 400. A body read timeout gives 408. The server adds
`Retry-After: 1` to 503 responses.

A fault returns 500 with `{"error":"InternalError","trace":"…"}`. Engine
trace ids are numeric strings and transport trace ids have an `http-`
prefix. A `commit error` on a write sets `"committed": true` and uses
the application error's status. A transport failure after a known durable
commit, such as failure to issue the cookie, also sets that marker. If the
server stops with a write's durability unknown, it closes the connection.
A lost connection or an invalid reply can leave the client unsure whether
a write committed. [Request keys](11-request-keys.md)

## Sessions

A cookie binding names a request input such as `session`. The transport
rejects that field in the body and reads it from the cookie. If the cookie
is missing, the transport omits an optional input, supplies `null` for a
nullable input, or requires a session for a required input. An eligible
keyed write can replay a matching result without the cookie. Cookie
parsing ignores unrelated and malformed pairs and rejects duplicate valid
values for the bound cookie.

On the issuing request, the transport removes the token and expiry from
the answer and sends them as a cookie with a matching lifetime. It clears
the cookie on a fresh configured clearing request's success, committed
error, or `Unauthorized` reply. Other routes leave the cookie alone on a
401, so a late response from another tab cannot clear a fresh login.
Replay replies carry no cookie actions.

The cookie name starts with `__Host-` and its flags include `HttpOnly`,
`Secure`, and `Path=/`. It uses `SameSite=Strict` by default and
`SameSite=None` when cross-origin credentials are configured. A present
`Origin` must match the canonical public origin or an origin on the
allowlist. The server echoes an allowed origin in CORS responses.

## Configuration

The Rust HTTP contract names the base path, exposed requests, session
binding, and status overrides. In the forum, `forum::http()` supplies it
to both the server and the client generator. Startup checks the request
addresses and shapes against the registry, rejects paths that a browser
rewrites, and checks exposure across transports.

Deployment settings supply the bind address, public origin and allowed
origins, resource limits, timeouts, and durability settings. Exact
canonical HTTP or HTTPS origins are required, with lowercase scheme and
host and the default port omitted. The forum reads deployment settings
in `src/bin/serve.rs`. [Forum server settings](../../example-apps/forum/README.md)

## The TypeScript client

The generator emits types and fetch methods for exposed requests.
`createClient()` provides `client.call(address, input, …)` and
`client.requests[address](input, …)`. Cookie-bound inputs and fields
moved into an issued cookie are omitted from the types. Identities are
branded strings, times are branded `Millis`, and decimals are branded
`Decimal` strings. Classifications are string unions. An optional field
can be omitted, and a nullable field can hold `null`.

The client requires HTTP 200 and a JSON content type for a successful
answer. It checks UTF-8, duplicate keys, and integer spelling before
using the data. It validates the declared answer fields, ignores extra
answer fields, and rejects duplicate members of sets. A malformed answer
or error envelope produces `InvalidResponse` with the HTTP status.
The client checks error codes and statuses and accepts the server's
`committed` marker for a code declared by a `commit error` on that
write route, or for a committed transport fault. Calls accept an abort
signal. Automatic network retries use the same request key.

## Tests

The forum runs its wire replay through the HTTP server on an ephemeral
loopback port with a file journal. The 411-step replay combines 370 HTTP
requests, 23 setup steps, and 18 direct concept steps. It checks statuses
and error envelopes and restarts the server at reproducibly selected
steps. A separate session test checks cookies across password changes.
The HTTP crate also checks admission, request validation, timeouts, and
shutdown. The forum checks its `client.ts` snapshot. The HTTP crate
compiles the generated Blog client with `tsc --strict` and
`--exactOptionalPropertyTypes`, and exercises it against a live server.

## Open questions

- If a caller needs `GET` for app requests, consider an explicit list of
  read-only routes with no cookie side effects and one JSON input parameter.
- Consider bearer sessions when a non-browser client needs them.
