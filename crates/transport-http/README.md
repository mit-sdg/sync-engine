# transport-http

`transport-http` serves an engine app's request registry over HTTP/1.1.
Keep the app's `Contract` in its library and fill in deployment `Settings`
in its server binary. This crate is early and unpublished.

For a Blog instance started by `start_blog`, the server call looks like this:

```rust,ignore
use transport_http::{Contract, Settings, serve};

serve(start_blog, Contract::new("/api"), Settings::default(), std::future::pending())?;
```

The startup function receives the flow time, seed, and OS entropy function.
With this contract, `POST /api/register` with JSON `{"name":"ari"}` returns
`200` and `{"user":"Accounting.Users~1"}` on a new Blog instance.

To seed the app or run an admin operation, take the `WriterHandle` from
`Settings::on_listening` and call `writer.run(|app, now, seed| ...)` after
readiness. The call blocks for its result and shares the HTTP queue.
It returns `RunError::Full` if that queue is full. The writer drains
`after` reactions before taking the next job.

An explicit shutdown future or SIGINT/SIGTERM stops accepting connections
and drains the writer. Deploy behind a TLS-terminating proxy. Set
`public_origin` to the browser-facing origin and list any additional
frontend origins in `allowed_origins`.

Use `client_ts::<App>(&contract)` to generate `client.ts` from the same
contract. In TypeScript, `createClient()` uses the page's origin and sends
same-origin credentials by default. Pass `baseUrl` for a different server
origin or proxy prefix, and `credentials: "include"` for cross-origin
cookies. Call a request with `client.call(address, input)` or
`client.requests[address](input)`. Both return a result with an `ok` tag.
Integers use safe JSON numbers. Decimal answers use branded strings, and
decimal inputs also accept safe integers.

Run the HTTP integration tests with `cargo test -p transport-http`. The
client test requires Node with `npx` and Bun on `PATH`. It runs a pinned
TypeScript compiler and calls a live Blog server with the generated client.
To refresh the Blog snapshot, run
`UPDATE_EXPECTED=1 cargo test -p transport-http --test http generated_blog_client`.
The [HTTP transport plan](../../notes/engine/07-http-transport.md) specifies
the wire contract.
