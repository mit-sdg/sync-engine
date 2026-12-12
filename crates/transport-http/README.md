# transport-http

A Rust sync-engine app declares named requests with typed inputs and answers.
`transport-http` serves the requests you choose over HTTP/1.1 and
generates a TypeScript client for them. The server accepts JSON. The
client checks each answer against the type the app declares.

## Registering a user

[Tasks](../../example-apps/tasks/README.md) is a team task board.
Its [`accounts.composition`](../../example-apps/tasks/app/compositions/accounts.composition)
file describes how the app combines operations into requests. This
request creates an account.

```text
request register(username, password) at "/auth/register"
  user = Authenticating.register(username, password)
  answer (user)
```

The request name is `register`. In TypeScript, look up the method by
its address with `client.requests["/auth/register"]`. The generated
client sends `POST /api/auth/register`. The Tasks server matches that
path exactly.

[`Authenticating`](../../example-apps/tasks/app/concepts/Authenticating.concept)
is a *concept*, a part of the app with its own data and operations.
Its state includes a set called `Users`. An *action* can change that
data. Here `Authenticating.register` adds a user to `Users`. The answer
has one field, `user`. In this example, `Authenticating.Users~1`
identifies the new user `ada`. Treat the number after `~` as an opaque ID.

The [Tasks build script](../../example-apps/tasks/build.rs) calls
[codegen](../codegen/README.md) to generate Rust code for the app.
The app exposes a *request registry* through the
[`engine::Served`](../engine/src/serving.rs) trait. Its `requests()`
method returns a Rust slice with one entry per request. Each entry
holds the input and answer types, possible error codes and the request
function that calls the [engine](../engine/README.md).

An *HTTP contract* selects addresses from the registry and gives them
a common base path. [`tasks::http()`](../../example-apps/tasks/src/lib.rs)
returns a `transport_http::Contract`. This excerpt shows just the base
path and the registration address.

```rust
transport_http::Contract::new("/api").expose(["/auth/register"])
```

`transport_http::client_ts` can generate a client for this one address.
At startup, `transport_http::serve` first
[checks that every registry address has an assignment](docs/reference.md#request-exposure).
Tasks exposes some addresses over HTTP and assigns the rest to *drivers*,
which call the app from inside the server.

Both functions check the contract against the registry. Tasks passes
`tasks::http()` to both and includes the generated
[`client.ts`](../../example-apps/tasks/client.ts) in the repository.
A [snapshot test](../../example-apps/tasks/tests/client.rs) checks that
it matches the generator's output.

The picture shows how the client and server read the same contract and
registry to agree on the HTTP path for registration.

![The Tasks contract has the base /api and exposes /auth/register, which the registry maps to register. client_ts and serve both read the contract and the registry. client_ts writes the path /api/auth/register for the address /auth/register, serve routes that path to register, and the client's POST to that path gets 200 with the user field.](docs/images/one-contract.svg)

## Run the server and client

Use a Unix shell, Rust 1.100, a C compiler, curl and Bun. The parser
that reads the app at build time uses native code to check stack space.

Run the commands from the workspace root in two terminals. Start with
no other `TASKS_*` settings and a fresh server. This example keeps
accounts in memory and uses a disposable password.

In the first terminal, start the server.

```sh
TASKS_IN_MEMORY=1 TASKS_BIND=127.0.0.1:18089 TASKS_PUBLIC_ORIGIN=http://127.0.0.1:18089 \
  cargo run --quiet -p tasks --bin tasks-serve
```

The server prints a warning to standard error and its address to standard
output. Leave it running.

```text
Warning: TASKS_IN_MEMORY=1, tasks writes are temporary
Tasks listening on 127.0.0.1:18089
```

In the second terminal, check whether the app accepts requests. Each
curl command prints the JSON body followed by the HTTP status.

```sh
curl -sS -w ' %{http_code}\n' http://127.0.0.1:18089/health/ready
```

The port can open before the app is ready. If you get 503, repeat the
check until you see this result.

```text
{} 200
```

### Short username

Send the request with a two-letter username.

```sh
curl -sS -w ' %{http_code}\n' -H 'Content-Type: application/json' \
  -d '{"username":"ad","password":"example-only"}' \
  http://127.0.0.1:18089/api/auth/register
```

`Authenticating.register` requires a username of 3 to 32 characters.
When the action refuses to add a user, the error code names the reason.
For `UsernameInvalidLength`, Tasks overrides the [default status of
409](docs/reference.md#errors) with `.status("UsernameInvalidLength", 400)`.

```text
{"error":"UsernameInvalidLength"} 400
```

### Register and retry

Registration is a *write*, a request that can change app data. A
[request key](docs/reference.md#request-keys) identifies one write
across attempts. For a keyed registration, the server records the
answer with the new account. If the key is still valid and the record
exists, a retry with the same key and input gets a *replay*. The
server returns the answer without running the action again.

Keep the key secret. Anyone with the key and matching input can
retrieve the recorded answer.

The method signature is `register(input, signal?, requestKey?)`.
The first two calls pass `undefined` for the optional cancellation
signal and share a key. The third lets the client generate a new key.

In the second terminal, run the script with the username `ada`.

```sh
bun run - <<'TS'
import { createClient, createRequestKey } from "./example-apps/tasks/client.ts"

const client = createClient({ baseUrl: "http://127.0.0.1:18089" })
const register = client.requests["/auth/register"]
const input = { username: "ada", password: "example-only" }
const key = createRequestKey()

console.log(JSON.stringify(await register(input, undefined, key)))
console.log(JSON.stringify(await register(input, undefined, key)))
console.log(JSON.stringify(await register(input)))
TS
```

The script prints one client result per call. When `ok` is true,
`value` holds the answer. Otherwise `error` holds the error code.
The client checks the HTTP status and omits it from these results.

```text
{"ok":true,"value":{"user":"Authenticating.Users~1"}}
{"ok":true,"value":{"user":"Authenticating.Users~1"},"replayed":true}
{"ok":false,"error":"UsernameTaken"}
```

The second call gets a replay. With a new key, the third call runs
the action again and finds that `ada` already has an account. Tasks
keeps the default 409 for `UsernameTaken`.

Press Ctrl-C in the first terminal to stop the server. This discards
both the account and the recorded answer.
For a store that survives restarts, see the
[Tasks server instructions](../../example-apps/tasks/README.md).

## Further reading

[How the server handles a request](docs/how-it-works.md) follows
registration through the server and explains when a write can still
succeed after the connection closes. The [reference](docs/reference.md)
covers the Rust API, HTTP messages and TypeScript results. The design
notes cover [HTTP](../../notes/engine/07-http-transport.md) and
[request keys](../../notes/engine/11-request-keys.md).

## Development

The [client test](tests/http/client.rs) needs Node with `npx` and Bun
on `PATH`. It runs the TypeScript compiler offline. To cache the version
it uses, run `npx --yes --package typescript@5.9.3 tsc --version`.

```text
Version 5.9.3
```

Run these checks from the workspace root.

| Command | What to check |
| --- | --- |
| `cargo test -p transport-http` | The [tests](tests/http/) pass, including the type checks (`--strict --exactOptionalPropertyTypes`) and calls to a live server. |
| `cargo doc -p transport-http --no-deps` | Cargo generates `doc/transport_http/index.html` in the target directory. |

The transport tests use a fixture app called Blog. After an intentional
change to the generated client, refresh the
[Blog snapshot](tests/fixtures/blog/client.ts).

```sh
UPDATE_EXPECTED=1 cargo test -p transport-http --test http generated_blog_client
```

Check the test output for this line.

```text
test client::generated_blog_client ... ok
```

Review the changes to `tests/fixtures/blog/client.ts`.
