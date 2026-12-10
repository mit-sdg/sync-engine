# transport-http

`transport-http` serves an engine app's request registry over HTTP/1.1.
Keep the app's `Contract` in its library and fill in deployment `Settings`
in its server binary. This crate is early and unpublished.

For a Blog instance with only the `/register` request started by `start_blog`, the server call looks like this:

```rust,ignore
use transport_http::{Contract, Settings, serve};

let contract = Contract::new("/api").expose(["/register"]);
serve(start_blog, contract, Settings::default(), std::future::pending())?;
```

The startup function receives the flow time, seed, and OS entropy function.
With this contract, `POST /api/register` with JSON `{"name":"ari"}` returns
`200` and `{"user":"Accounting.Users~1"}` on a new Blog instance.

To seed the app or run an admin operation, take the `WriterHandle` from
`Settings::on_listening` and call `writer.run(|app, now, seed| ...)` after
readiness. The call blocks for its result and uses the write queue. The callback starts
at a durability barrier. Its after runs and their writes are durable before
its result is returned.
Use `writer.run_shared(|app, now, seed| ...)` for snapshots and other work
that needs a durability barrier and can use shared app access. A full write
queue returns `RunError::Full`. The writer drains
`after` reactions before registering the parent reply, including reactions
queued by those reactions. The reply waits for their durability, including
when the parent returns a committed error. An after run that can neither
finish nor record its failure fails the waiting reply and stops the server.
A callback must finish without waiting on other writer work, including work
submitted through HTTP or through another thread.

Read-only requests run on a pool of threads under shared access.
`Settings::reader_threads` defaults to the process's available cores minus
one, with a minimum of one. `Settings::queue_size` applies independently
to the read and write queues. A full queue returns HTTP 503.

With a journal, the writer syncs after a flow if no write is queued. A pending
`after` run counts as a queued write. Under load it syncs when the batch reaches
`Settings::commit_batch_writes` (64 by default) or its oldest write has
waited for `Settings::commit_batch_age` (10 ms by default). The writer checks
the age between flows. Replies wait until all writes they could have seen
are durable, including reads and refused requests. The shutdown log reports
journal writes, syncs, and mean writes per sync.

An explicit shutdown future or SIGINT/SIGTERM stops accepting connections,
drains both queues and after runs, and syncs the final batch. If a sync fails
or the writer stops unexpectedly, the listener closes. Writer-handle calls
still waiting receive `RunError::Stopped`. The server returns an error
after a short reply grace. A panicking connection task closes its connection
and the server keeps serving. A server executable can call
`install_panic_hook()` at startup to record panic locations and messages
through the bounded logger. This replaces the process-wide panic hook.
Use `report_fatal` for an exit diagnostic, then return an exit code.
### Request exposure and drivers

List public request addresses with `Contract::expose`. That list controls
both routing and `client_ts`. An address without an HTTP route returns 404.
Register each in-process driver in `Settings::drivers` with its addresses
and the concept instances it watches.
Startup requires one transport per request. Test harnesses can reserve
unserved addresses in `Settings::test_only`.

A driver samples `durable_sequence` before querying for work and passes it to
`wait_past` with the next deadline from the app clock, if any. A commit wakes
the driver once a change to a watched instance becomes durable. Requests and
reports wait for queue space and a durable reply. Claim work with a request
before starting an effect. At shutdown, check for `Stopping` and finish
in-flight effects by their deadlines. `report` stays available until the
drivers have joined or the shutdown deadline expires. The writer then drains and syncs. A blocked driver is detached at the deadline.

### Outcomes

When the server stops with a reply waiting, a request whose flow did not
commit receives HTTP 500 `InternalError`. A request whose flow committed
receives the same fault with `"committed": true` if its commit is durable.
This includes a durable parent whose after runs could not finish. If its
commit is still unsynced, the server closes the connection without an HTTP
reply. The client reports a network error and the outcome is unknown.
Check the outcome before retrying a write sent without a key.

Deploy behind a TLS-terminating proxy. Set
`public_origin` to the browser-facing origin and list any additional
frontend origins in `allowed_origins`.

Use `client_ts::<App>(&contract)` to generate `client.ts` from the same
contract. In TypeScript, `createClient()` uses the page's origin and sends
same-origin credentials by default. Pass `baseUrl` for a different server
origin or proxy prefix, and `credentials: "include"` for cross-origin
cookies. Call a request with `client.call(address, input, signal?, requestKey?)` or
`client.requests[address](input, signal?, requestKey?)`. Both return a result
with an `ok` tag. A successful payload
must match its declared answer fields, including unique set members and
plain safe integers in the response text. Replies use `application/json`
and valid UTF-8 with unique JSON field names. Successful replies use
HTTP 200. New answer fields are accepted. The
client checks error codes, statuses, traces and whether the route and code
can keep writes. A malformed payload or error envelope returns
`InvalidResponse` with the HTTP `status`. Older clients also return
`InvalidResponse` for error codes introduced in a later deploy. After
sending a write, a `NetworkError` or `InvalidResponse` can leave its outcome
unknown. Keep the original key for another attempt.
Integers use safe JSON numbers. Decimal answers use branded strings, and
decimal inputs also accept safe integers.

### Request keys

The generated client makes an `Idempotency-Key` for each eligible write
and makes at most three attempts on a network failure. A keyed call that
ends with a `NetworkError` or `InvalidResponse` returns the key in
`requestKey`. Pass that key with the original input to retry the same write.
To store a queued write across reloads, save its key from `createRequestKey()` with the input
before sending it and pass that key to every attempt. After
`RequestKeyExpired`, check the outcome before creating a new key.

The key is a bearer secret formatted as epoch milliseconds, a dot, and
32 to 128 hexadecimal digits encoding 16 to 64 random bytes. The default
retention window is 24 hours. Read requests ignore keys. Requests that
return a credential type reject keys, including when the credential is
returned in the JSON body. A wire type marks its shape with `Shape::Credential`.
The engine compares the request address and decoded
input, excluding the session cookie. A mismatched retry gets HTTP 409
`RequestKeyReused`. Expired keys get HTTP 409 `RequestKeyExpired` and
invalid keys get HTTP 400 `RequestKeyInvalid`.

Replays send the original response body with the `Idempotent-Replayed: true`
response header. A committed error still includes `"committed": true` in
its body. The TypeScript client reads the header and adds `replayed: true`
to its result. A replay leaves the client's session cookie alone.

Serve generated clients against servers at least as new as the clients.
Keep request-key support on every server while clients that use keys are
active, including during rollbacks. A server that ignores request keys
can execute a retried write again.

Run the HTTP integration tests with `cargo test -p transport-http`. The
client test requires Node with `npx` and Bun on `PATH`. It checks types with
TypeScript 5.9.3 from the local npm cache and calls a live Blog server with
the generated client. To populate the cache, run
`npx --yes --package typescript@5.9.3 tsc --version` once.
To refresh the Blog snapshot, run
`UPDATE_EXPECTED=1 cargo test -p transport-http --test http generated_blog_client`.
The [HTTP transport plan](../../notes/engine/07-http-transport.md) specifies
the wire contract.

The server accepts up to `Settings::connection_limit` connections at once
(128 by default). Each occupies a slot through keep-alive and response
delivery. Set the proxy's upstream connection and keep-alive limits with that
budget in mind. Configure a downstream response-write timeout that closes the
corresponding upstream connection when the client stalls. Also set an upstream
response deadline suitable for the app's flows. The server enforces separate
header and body read deadlines. `Settings::response_timeout` (30 seconds by
default) closes a connection when a response cannot be written to the socket
in time. The one-second shutdown reply grace starts when the writer stops.

Use the browser's serialized origin for each origin setting, including any
non-default port and omitting the trailing slash. The server rejects
non-canonical origins at startup. Status overrides apply to application
replies. A 503 carries `Retry-After: 1`. HTTP/1.1 requests require a single
`Host` header. Hyper handles malformed
framing before it reaches the API service, so those responses can omit API
headers and request logs. `Settings::json_value_limit` (16,384 by default)
counts the root and each nested JSON value. Requests over that limit receive
`400 BadInput`. Contract paths must retain their spelling when resolved by
a browser.

JSON numbers use plain integer notation within ±(2⁵³−1), with no fractional
part or exponent. Send decimal values as plain decimal strings. A decimal input also accepts an integer. A generated
request whose answer contains an out-of-range integer faults before commit.
Faults carry an engine `trace` whose stored fault has the flow's `now` and
`seed`. Read faults record the effective read time and a seed of zero.
Generated apps retain their latest 256 faults and latest 256 failed `after` runs. Each failed reaction hands its replay inputs to the logger even
if its stored fault has expired. Transport failure IDs start with `http-`.
`InternalError` always carries a trace and uses status 500. If rendering or
issuing a cookie fails after a request that may write succeeds, the 500
answer includes `"committed": true`.

Session cookies carry text tokens. Clearing routes clear the cookie on
success, a committed error, or `Unauthorized`.

The logging thread writes to stderr. The server drops log lines when the
256-line handoff fills and reports the count when the sink resumes. Shutdown
allows up to 100 ms for a final log flush.
