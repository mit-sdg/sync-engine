# Task: transport step 4, serving the forum

Plan: `notes/engine/07-http-transport.md`. Builds on steps 1–3.

## What to build

1. **The forum's API contract** (`forum::http()`, a `transport-http`
   `Contract` in the forum library): the base path `/api`; the session
   cookie bound to the `session` input, issued by `login` (token and expiry
   from its answer), cleared by `logout` and `changePassword`; status
   overrides only where the convention is wrong for a forum code (list each
   with its reason). A test checks it against the registry.
2. **`example-apps/forum/src/bin/serve.rs`:** a few lines that read the
   deployment settings from environment variables (bind address, public
   origin, allowed origins, body limit, queue size), start the forum with OS
   entropy, and serve until a signal. Document the variables in the forum's
   README, with a local run (`cargo run -p forum --bin serve`) and a `curl`
   example.
3. **Commons' 411 fixture steps over real HTTP:** the existing replay
   harness runs every `send` step through a live server on `127.0.0.1:0`
   (setup and direct concept steps still go through `without_reactions` on
   the server's app, before the HTTP steps that depend on them), with
   sessions carried as cookies, not body fields. Same result as in process:
   410 of 411, the commons fixture bug asserted explicitly. Also check the
   statuses the convention gives each fixture error.

## Rules and done means

Follow `AGENTS.md`. Don't commit or edit `notes/`. Workspace tests, clippy
with `-D warnings`, `fmt --check`, docs; the forum's `client.ts` snapshot
current.

## Report back

The contract as written, `serve.rs` in full, the replay's per-fixture
results over HTTP, judgment calls.
