# Effects and timers: drivers

Decided 2026-12-09 with the advisory board (rounds 29 and 30), for the lead
designer to comment on. Nothing here adds SSF or composition syntax.

## The model

An app talks to the outside world (sends mail, calls a provider, acts at a
time) through **concepts with drivers.** An action records the intent as a
row in the concept's state, inside the flow that decided it, so a flow that
rolls back leaves nothing to send. A **driver** is Rust code outside the
writer that performs the effect and reports the outcome.

A driver is an **in-process transport**: it delivers ordinary requests,
declared in the app's compositions like any other, through the same writer
path HTTP uses. It finds work with a read-only request (whose answer, by the
release rule, waits until everything it saw is durable) and changes state
only with write requests:

```text
request pendingMail(limit: Count) at "mail pending"
  answer Mailing.getPending(limit)

request claimMail(message) at "mail claim"
  attempt = Mailing.claim(message)                 -- NotClaimable answers NotClaimable
  answer attempt

request mailSent(message, generation) at "mail sent"
  Mailing.markSent(message, generation)
  answer (message)

request timerDue(job) at "timing due"
  Timing.due(job)                                  -- reactions do the rest
  answer (job)
```

**A driver claims before it acts.** A durable read only finds candidates;
the driver sends only after a claim request (Queued to Attempting) has been
answered, so two polls can never both send. Reports may be delivered twice
after a crash or timeout, so a repeated report answers success, never a
refusal.

## Which transport serves which request

Each transport serves only the requests its configuration lists (default
deny), configured in Rust next to the app, never in the language and never
by a naming rule. HTTP serves only the requests its contract lists, and the
generated `client.ts` contains only those. Each driver registers the requests
it delivers. Startup refuses, as error values, a request served by both HTTP
and a driver, and a request served by nothing unless it is marked test-only.
A request a client can't reach answers HTTP 404.

## Delivery guarantees

The engine has no delivery setting. Each concept's stages and principle say
what a crash leaves:

- **Mailing ships at least once.** Stages Queued, Attempting (attemptedAt,
  attempts), Sent (sentAt), Failed (reason, retryAt). An Attempting row older
  than a lease can be claimed again, which is how a send interrupted by a
  crash is retried. Retry, backoff, and giving up are the concept's state and
  actions, not engine policy.
- **The idempotency key** passed to the provider is the store's id, the
  message's identity, and the message's enqueue generation. Enqueuing again
  after delivery starts a new generation, so it is sent again; the store id
  keeps a new store's reused `~17` from colliding with an old one. A provider
  that deduplicates by key absorbs a resend; plain SMTP may deliver a resend
  twice, bounded by the sends in flight, and Mailing's principle says so.
- An Unknown outcome (for providers where a duplicate is unacceptable, such
  as payments) is added with the first concept that needs it.

## Time

Time is a concept with a driver, `Timing [Subject]`, not an engine feature:

- Jobs with a Subject, a Topic (a value), and `scheduledFor`, unique
  subject and topic, so scheduling again replaces the time.
- `schedule(Subject, Topic, at: Time) : (Job)`, `cancel(Job)` (refuses
  JobNotFound), `due(Job) : (Subject, Topic)`, which removes the job and
  refuses JobNotDue when the flow's `now` is before `scheduledFor` (so a stale
  wakeup after rescheduling or cancelling does nothing).
- Queries `nextDue() : optional (scheduledFor)` and `dueBy(limit) : many
  (Job)`, ordered by `scheduledFor`, then identity.

A due flow gets the writer's clamped `now`. Jobs missed while the app was
down fire once, late, in that order. A concept that must not act late still
checks validity on access (a session past its expiry is invalid even before
its job fires).

## The engine

- **One wakeup facility:** a wait on the durable sequence,
  `wait_past(sequence, deadline) -> Advanced(sequence) | Deadline | Stopping`.
  A driver samples the durable sequence before its work query, then waits
  past it, so a commit between the query and the wait is never missed. No
  fixed-interval polling.
- Drivers read the app's clock source, never the system clock directly.
  Tests inject the clock and step drivers explicitly; no test sleeps.
- **Backpressure:** each driver bounds its sends in flight; claims and
  reports are blocking sends into the writer's bounded queue and are never
  dropped; the backlog is the durable rows themselves. Pending reads take a
  limit, oldest first.
- **Shutdown:** Stopping wakes every driver; they stop claiming; sends in
  flight get a deadline and report; drivers are joined; then the writer
  drains and syncs. Rows left Attempting are reclaimed after the lease.

## Not chosen

- **Engine-level `at` lines and an `outside` section in SSF** (Opus, round
  29): clearer specs, but new syntax; revisit if specs hide which actions the
  outside world asks.
- **Drivers calling actions directly:** would duplicate what requests already
  give (one flow with reactions, the release rule).
- **Exposure by a naming rule** (for example, addresses without `/`): one
  typo would expose a timer to the internet.
- **Timing jobs with Fired and Cancelled stages** (Astra): keeps history that
  grows; replacing the time and removing fired jobs gives the same safety.
