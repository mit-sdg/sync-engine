# Task: the transport, second review's fixes

Two fresh reviewers (Astra, Sol) read the whole transport at 5f3d2e58; their
answers, with reproductions, are in
`/mnt/dev-temporary/sync-engine/scratch/review-transport/answers/`. The
decisions they led to are in `notes/engine/07-http-transport.md`, "After the
second review" (read it, and the rest of the plan). Every fix gets a
regression test. The bar: stable, minimal, very robust.

## Must fix

1. **Cookie clearing** only on a clearing request's success or committed
   error, and on any `Unauthorized`. Test with a cookie jar: log in, change
   the password with a wrong old password (session kept, `/auth/me` still
   works through the jar), then correctly (cleared).
2. **A dead writer stops the server:** answers waiting requests with 500,
   a short reply grace, then `serve` returns an error. Panic reports go
   through the bounded logger (the default hook writes to stderr
   synchronously; the server binary installs a non-blocking hook through a
   small `transport-http` function, or an equivalent that never blocks).
   Test with stderr attached to a full pipe: the writer panics, readiness
   falls, and the process exits.
3. **A response write deadline** (a setting): a reader that stalls while
   the answer is sent loses its connection; with one admission slot, a
   stalled reader no longer blocks a health check beyond the deadline.
4. **A decoded-input budget** (a limit on the number of JSON values per
   request, a setting with a sensible default); a missing or repeated `Host`
   is 400; contract paths (base path included) that a browser would
   rewrite are contract errors (two routes that normalize to one path; an
   encoded dot segment; a backslash).
5. **The generated client** checks each successful answer against the
   request's answer shape (shape tables emitted as data, one generic
   checker in the runtime; identities by kind, integers safe, decimals as
   strings, optional and nullable fields, rows, lists) and answers
   `InvalidResponse` on a mismatch; malformed error envelopes
   (`"committed": "true"`) are `InvalidResponse`; calls accept an optional
   `AbortSignal`; the client's documentation says a `NetworkError` or
   `InvalidResponse` after sending leaves a write's outcome unknown.
6. **Faults kept by the app are capped** (the most recent ones, a fixed
   number); `Served` loses its unused `wire` requirement.

## The forum

`serve.rs` exposes the admission limit and the header, body, queue, and
response deadlines (environment variables); the forum README's deployment
section carries the proxy requirements (private upstream, `Origin`
preserved, exact HTTPS origin, deadlines both ways, no automatic retry of
POSTs, a connection budget under the upstream cap, rate limits on sign-in).
The HTTP replay: a browser-style cookie sequence alongside the per-step
cookies; the clock for the next step set at a writer boundary; the
missing-session exception narrowed to exactly the steps it covers. Note in
the forum README that its feed and thread answers are not yet bounded in
size (a follow-up for the forum's compositions).

## Smaller and steadier

One checked route description (path, cookie policy, overrides) used by both
the server and the client generator; one trace identifier format in answers
and logs; a biased `tokio::select!` (Tokio's `macros` feature) in place of
the hand-written event loop. Fix the two timing-sensitive tests (the
rejected-upload write race; the header deadline's upper bound). Report the
line counts after.

## Rules and done means

As before. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
the transport tests pass five runs in a row; the forum replay 410/411 over
HTTP.
