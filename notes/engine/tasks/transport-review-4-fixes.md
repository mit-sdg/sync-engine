# Task: the transport, fourth review's last fixes

The verification round (Astra, Opus) confirmed every earlier fix; answers
in `/mnt/dev-temporary/sync-engine/scratch/review-transport-4/answers/`.
Opus is happy once item 1 is done; Astra asked for the client items below.
Decisions: `notes/engine/07-http-transport.md`, "After the fourth review".
Each change gets a test. Keep it small.

1. **Proxy keep-alive:** the forum README's deployment section requires the
   proxy's upstream idle timeout to be shorter than `FORUM_HEADER_TIMEOUT_MS`
   (which is also the idle timeout), with the Caddy (`transport http {
   keepalive 4s }`) and nginx (`keepalive_timeout 4s;` in `upstream`)
   settings, and why (a POST on a connection the server is closing becomes a
   502 the proxy will not retry).
2. **The client** rejects, as `InvalidResponse` with the status: an answer
   whose status is not 200 or whose content type is not JSON; invalid UTF-8
   (decode strictly); duplicate field names at any depth (extend the
   raw-text scan that already checks numbers); a set whose members repeat
   when decimals are compared as the engine compares them (`"1"` equals
   `"1.0"`), nested rows included. Test each with a loopback responder and
   raw bytes.
3. **Small:** a clearing request that answers `Unauthorized` also clears the
   cookie; `HEAD /health/live` and `/health/ready` answer like `GET`; the
   client's documentation says that an error code added in a later deploy
   reads as `InvalidResponse` in older clients.

Rules and done means as before: workspace tests, clippy with `-D warnings`,
`fmt --check`, docs, `tsc --strict`; transport tests five runs in a row; the
forum replay 410/411 over HTTP. Don't commit or edit `notes/`.
