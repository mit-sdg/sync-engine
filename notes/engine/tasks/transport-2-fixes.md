# Task: `transport-http`, review fixes

Follows `transport-2-server.md` (merged as f88efc4). Two fresh reviewers
(Astra, Sol) agree; their answers, with reproductions, are in
`/mnt/dev-temporary/sync-engine/scratch/review-transport-http/answers/`. Read
the updated plan, `notes/engine/07-http-transport.md` ("The wire",
"Errors"): three decisions were added after the review. Every fix gets a
regression test. The bar is unchanged: stable, minimal, very robust.

## Must fix

1. **Bounded resources before the queue.** A connection admission limit
   (a setting; accept waits for a permit), so sockets, bodies, decoded
   inputs, and rendered answers are bounded in total, not only per request.
   Document the proxy limits the server relies on (response write
   timeouts). Shutdown gives queued and in-flight replies their time (the
   one-second grace must not start before the writer has drained).
2. **No blocking log writes on the runtime or the writer.** A bounded
   handoff to a logging thread; when full, drop lines and report how many
   were dropped. A fault's trace id, `now`, and `seed` are recorded when
   the fault happens (in the engine's trace), not only when the reply is
   rendered; engine trace ids and transport-only failure ids are told
   apart.
3. **Numbers (decided):** integers within ±(2^53−1), decimals as JSON
   strings (a decimal input also accepts an integer), checked by the
   engine's wire encoding inside the flow, so an unrepresentable answer
   faults and rolls back. Plain decimals of any supported length decode
   and encode (the expansion limit is only for exponent notation). Remove
   `serde_json`'s `arbitrary_precision`; validate numeric lexemes in the
   HTTP codec.
4. **After commit (decided):** a transport failure after the flow
   committed (rendering, issuing the cookie) answers 500 with
   `"committed": true` and a transport failure id. Test with a request that
   writes and then cannot be rendered or cannot issue its cookie (oversized
   or invalid token); assert the answer and the state.
5. **Settings checked at startup:** origins (scheme, host, port in range,
   no wildcards), timeouts within what the timer can represent, limits
   nonzero; a bad setting is an error value. Connection-task failures are
   observed and logged, and turn readiness false if they mean the server
   cannot serve.
6. **Status overrides apply to application answers only;** transport
   rejections keep fixed statuses. Reject transfer codings other than a
   lone `chunked`. Early 403 and 415 during an upload get the same bounded
   drain as 413.

## Tests to add or fix

Two requests on one keep-alive connection; malformed framing followed by a
health check; a stalled response reader while another client is served and
shutdown drains; mixed load across the admission limit (synchronized on
gates, not sleeps); the header timeout with an upper bound; a controllable
queue deadline instead of 100 ms in the queue tests; the real
`Shape::Optional` cookie branch; cross-origin without credentials (request
and preflight); an expired cookie; a log sink that stalls (readiness and
shutdown still respond); a fault whose reply is dropped before rendering
(the trace still has `now` and `seed`).

## Smaller

The reviewers see 100–200 lines to recover: each route's session policy
compiled once at contract check; response headers applied in one place; one
numeric path for decode and encode; simpler server event and shutdown
handling; one owner each for fault logging and queue bookkeeping. Tokio's
`rt` instead of `rt-multi-thread` while the server runs on a current-thread
runtime. Report the line count after the fixes.

## Rules and done means

As in `transport-2-server.md`. Workspace tests, clippy with `-D warnings`,
`fmt --check`, docs; the HTTP tests pass five runs in a row.
