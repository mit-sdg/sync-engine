# Round 30: drivers as transports

Answer only, no edits. You may read the repository at /home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon
(branch rust-engine). Background: round 29 (`notes/advisors/29-effects-and-timers/`), the language note
`notes/compositions/02-language.md` (section 5, "Requests do not know where they come from"; `after`
reactions and "Delivery"), `notes/engine/07-http-transport.md`, `notes/engine/09-group-commit-and-parallel-reads.md`
(the release rule, read-only requests, `WriterHandle`), and the forum's `example-apps/forum/app/concepts/Mailing.concept`.

## Decided after round 29

- **Effects are concepts with drivers.** An action records the intent as a row inside the flow; a driver
  (Rust code outside the writer) acts only on durable rows and reports back, which starts a new flow.
- **No new SSF syntax** for now (no `outside` section, no `at` lines). The contract is ordinary state,
  actions, refusals, and the principle. Time is a library concept `Timing [Subject]` with a driver; the
  engine has no timer feature of its own. Syntax can be added later if specs turn out to hide too much.
- **No engine-wide delivery guarantee.** The concept's stages state it (at least once with a stable
  idempotency key; or an attempt recorded durably before sending, with an Unknown outcome). Retries,
  backoff, and giving up are concept state.
- **Time:** a due flow gets the writer's clamped `now`; the row keeps its scheduled time and the action
  checks `now >= scheduledFor`. Missed one-shot timers fire once, late, in deterministic order. Tests
  advance a clock and step drivers explicitly; no test sleeps.

## The new idea

Requests are already transport-neutral: HTTP and a command line deliver them, and the transport is
configured outside the language. So **a driver is an in-process transport.** It finds work with a
read-only request and reports with an ordinary write request, both declared in the app's compositions:

```text
request pendingMail() at "mail pending"            -- read-only: Mailing.getPending()
  answer Mailing.getPending()

request mailSent(message) at "mail sent"
  Mailing.markSent(message)
  answer (message)

request timerDue(job) at "timing due"
  Timing.due(job)                                   -- reactions do the rest (expire a session, remind)
  answer (job)
```

Why it looks attractive: no new entry point into the engine (a request is already "run an action with
its reactions as one flow"); the driver sees only durable rows for free, because a read's answer is
released only once everything it saw is durable; the whole outside-world contract is visible in the
spec and the compositions; tests drive these requests exactly as the fixture harness drives HTTP ones.

## Please answer

1. Does "drivers deliver ordinary requests" hold up, or should drivers call actions directly? What breaks?
2. Exposure: every request has an address, so HTTP would serve `mailSent` to clients. How should the
   transports decide which requests each serves (server configuration, a naming rule, something in the
   language), so a client can never report a delivery or fire a timer?
3. Wakeups: what is the smallest engine facility a driver needs (a watch on the durable sequence? a
   deadline wait?), and how do backpressure and shutdown work with it?
4. Sketch `Timing [Subject]` (state, actions, refusals) and the Mailing changes (attempts, the
   idempotency key and its scope, an Unknown stage) that you would ship first.
5. The smallest first step and the tests that would convince you (including a crash just after the
   provider accepted). What would make you unhappy with it?
