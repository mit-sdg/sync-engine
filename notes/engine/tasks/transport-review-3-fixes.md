# Task: the transport, third review's fixes

A fresh reviewer (Astra) read the whole transport at c4c7025b; the answer,
with reproductions, is in
`/mnt/dev-temporary/sync-engine/scratch/review-transport-3/answers/astra.md`.
A second reviewer is reading in parallel; its findings may be added. The
plan: `notes/engine/07-http-transport.md`. Every fix gets a regression test.
The bar: stable, minimal, very robust.

## Must fix

1. **The client checks numbers on the raw text.** `JSON.parse` rounds
   `9007199254740990.5` and `1e-400` before `Number.isSafeInteger` sees them.
   Validate numeric tokens while their spelling is available (exact
   integral spellings such as `1e2` stay accepted), at any depth. Test with
   raw `Response` text, not `Response.json`.
2. **Failed `after` runs are archived without bound.** Give the failed-run
   archive the same retention as faults (the most recent, a fixed number),
   and capture each failure's trace, `now`, and `seed` when it fails, so a
   drain of more failures than the trace ring holds still logs every one.
   Test with 257 failing reactions.
3. **Fatal exits never wait on stderr.** Every fatal path in the forum
   binary (bad settings, a failed seed source, the writer stopping) exits
   with a code through the bounded diagnostic path; an observed
   connection-task panic ends `serve` after draining, like a dead writer.
   Test the actual forum binary with a full stderr pipe and an invalid
   `FORUM_BIND`.
4. **The client accepts only the error forms the contract can produce:**
   `InternalError` with a trace (and the right status), `committed` only on
   routes that can write and only with the codes that can be committed,
   transport codes only with their statuses; a `set` answer rejects
   duplicates (keep `set` distinct from `list` in the runtime descriptor).
5. **`committed: true` only when the request can write** (`request.writes`);
   a read-only request whose answer cannot be rendered, or whose cookie
   cannot be issued, answers 500 without it.

## Smaller

Quote every TypeScript row key with the existing `literal` function; build
`client.requests` once from the route table with a mapped method type
(keep `call` and the per-address typing and strict usage tests); one
internal constructor for JSON error envelopes. Test the response write
deadline with a controlled writer that returns `Pending` (keep one socket
test); make the TypeScript check use a pinned, cached compiler so a cold
machine does not depend on the npm registry (or fail with a clear message).

## Rules and done means

As before. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
the transport tests pass five runs in a row; the forum replay 410/411 over
HTTP. Report line counts after.
