# Engine roadmap

The Rust engine builds apps from SSF concept specifications and compositions.
The forum exercises the whole stack and provides the benchmark. Language and
engine work applies across apps.

## What exists

- **Concepts.** The `concept` crate reads `.concept` files and returns what
  was written, a checked schema when it can recover one, and diagnostics.
  Build scripts use `codegen` to generate typed state access, action and query
  traits, and wire codecs. A query given one of its concept's members receives
  that member's row. See [parsing](01-parsing.md),
  [checking](02-checking.md), and [code generation](04-codegen.md).
- **State.** The engine checks SSF's promises at commit. Sets have no
  defined order. Lookups by field or stage on a `seq` return members in its
  order. Tables allocate rows in pages and release empty pages. See
  [the store](05-store.md) and [sequence order](08-persistence.md#sequence-order).
- **Compositions.** The `app` crate checks concept instances and parameter
  bindings from `.app` files. The `composition` crate checks requests,
  reactions, views, and computations from `.composition` files and analyzes
  their flows. The generator emits the flow tree and the app. A request and
  its immediate reactions share a transaction. An `after` run has its own
  transaction and can resume from the journal. See
  [running compositions](06-running-compositions.md).
- **Serving.** The HTTP transport serves the requests the app exposes and
  generates a TypeScript client. A single writer runs writing flows. Ready
  reads can run in parallel. Group commit syncs several writes together. The
  transport releases answers after the state they depend on is durable. See
  [HTTP](07-http-transport.md) and
  [group commit and parallel reads](09-group-commit-and-parallel-reads.md).
- **Persistence.** The file journal records change sets, including edits to
  sequence order by member. Recovery uses a snapshot and replays the
  journal. The app can declare migrations for stored schema changes.
  The forum builds snapshots in the background from the log, and tests
  compare replayed state with live state. See [persistence](08-persistence.md),
  [migrations](12-migrations.md), and [snapshots](13-background-snapshots.md).
- **Effects and retries.** Drivers act on durable concept state and report
  through ordinary requests. Each concept defines its delivery promise.
  Request keys let a client retry a writing request for its recorded outcome.
  See [drivers](10-effects-and-drivers.md) and
  [request keys](11-request-keys.md).
- **Forum.** The forum exercises in-process requests, HTTP, recovery,
  migrations, timed session expiry, and concurrent mail delivery to a file
  provider. Its latest feed and inbox page with `limit` and an `after` cursor,
  and its activity feed with `limit`. See [the forum](forum-port.md) and [the
  comparison with Commons](forum-comparison.md).

## Next

- Design app-wide rules for policies such as sign-in, which a request can
  express in its own body.
- Settle what `Rule:` lines are for ([SSF discussion](../ssf/discussion.md),
  item 2), then rewrite the forum's remaining ones to match.
- Set up CI: a GitHub workflow using `cargo-nextest` (test binaries run in
  parallel), a fast job on every push (fmt, clippy with `-D warnings`, docs,
  tests, about 40 s here) and a slow job nightly or before merging (the
  ignored tests: the 30- and 300-kill crash runs and the full four-way
  replays, plus the million-row tests in release mode), with the build
  directory cached.

## Ideas for later

- Engine support for paging only if a measured feed needs it: pages by seq
  position first (the tags make "after this member" cheap), sorted value
  indexes only if that isn't enough. A view's `limit` and `offset` shrink the
  answer but still compute every row.
- A benchmark on the engine's own example app, once the forum and its
  benchmark have moved out.
- One performance comparison with the TypeScript Commons, once Commons on
  the engine replaces it: its `main` becomes a `legacy-typescript` branch,
  and the forum benchmark harness (`example-apps/forum/bench`, in this
  repository's history) runs against both. No comparisons after that.
- Add temporary references when an offline client needs to refer to a member
  before the server creates it.
- Decide retention policies for growing history. A collection field is part
  of its row in the journal. Consider entry-level edits when a workload
  shows that large collection fields make whole-row writes costly.
- Revisit parallel writes when a measured workload needs more writing
  capacity than one writer provides.
