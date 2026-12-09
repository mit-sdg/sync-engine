# Task: drivers, Timing, and mail delivery

Build the first step of `notes/engine/10-effects-and-drivers.md` (read it
first; it is the design). One timer and one outgoing message, end to end, in
the forum, which stays the end-to-end test. No SSF or composition syntax
changes.

## 1. Request exposure (default deny)

- The HTTP contract lists the requests it serves; nothing else is routed, and
  an unlisted request answers 404. `client_ts` is generated from the same
  list. The forum's `http()` lists its current requests.
- Drivers register the requests they deliver. Startup refuses, as error
  values with stable kinds, a request served by HTTP and a driver, and a
  request served by nothing unless marked test-only. Fixture and test
  harnesses may deliver any request.

## 2. The driver runtime

In the crate that owns the writer (no new crate unless a real boundary needs
one):

- In-process delivery of a request by address with wire input, answered
  through the release rule, sharing the writer path HTTP uses.
- `wait_past(sequence, deadline) -> Advanced | Deadline | Stopping` on the
  durable sequence; sample before the work query.
- Drivers read the writer's clock source; tests inject it and call a step
  function instead of running threads. No fixed-interval polling, no sleeps
  in tests.
- Bounded sends in flight; blocking sends into the writer queue; shutdown in
  the order the design gives (wake, stop claiming, deadline for in-flight,
  join, then the writer drains and syncs).
- The store's id (the journal header's `store`) is available to drivers; an
  app without a store gets a random id at start.

## 3. Concepts and compositions in the forum

- `Timing [Subject]` as designed (subject and topic unique, `due` removes the
  job and refuses JobNotDue before `scheduledFor`, `nextDue`, `dueBy(limit)`).
- Session expiry: starting a session schedules its expiry; a due expiry job
  ends the session. Sessions past their expiry stay invalid on access.
- Mailing: stages Queued, Attempting, Sent, Failed as designed; an enqueue
  generation; `claim` (with a lease for stale Attempting rows), `markSent`
  and `markFailed` scoped to the generation and answering success when
  repeated; `getPending(limit)` oldest first. Update its principle to say
  "at least once" and what a resend can do.
- The driver requests from the design note, served by drivers only.
- A mail driver with a provider trait; the forum ships a file provider that
  records one delivery per key and logs every raw attempt.

## Tests that must pass

- Kill after the provider accepted, before `mail sent` commits: after restart
  and the lease, one delivery per key; raw attempts at most in-flight + 1.
- Kill after a claim, before the send: the message is still delivered.
- A rolled-back flow and a failed sync never reach the provider.
- Two competing claims authorize one attempt; a late report leaves a newer
  generation untouched; enqueuing after delivery sends again with a new key.
- A cancelled or rescheduled timer never fires at its old time; a timer
  missed during downtime fires once, in order, with the clamped `now`.
- HTTP answers 404 for driver requests, `client.ts` lacks them, and startup
  refuses a configuration that serves one over HTTP.
- The forum's fixture replay still 410 of 411 (advance the clock and step
  drivers explicitly where needed); persistence and crash tests five runs in
  a row; no test sleeps.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
dependencies without a written reason. Don't commit, push, or edit `notes/`.
Workspace tests, clippy with `-D warnings`, `fmt --check`, docs. Report what
you built, line counts, anything in the design you had to decide or found
wrong, and the benchmark's single-core throughput before and after
(`example-apps/forum/bench/`) if session scheduling adds work per login.
