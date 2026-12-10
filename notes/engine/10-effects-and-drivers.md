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
- **Re-enqueuing coalesces.** Enqueuing a key whose generation is still
  undelivered (Attempting or Failed) replaces it with a new generation: one
  key is one logical message, and the newest content is what is delivered.
  A late report for the replaced generation changes nothing.
- **A success report is authoritative for its generation,** even if a newer
  attempt of it is in flight: every attempt uses the same key, so the
  provider accepted the message.
- **Every journal states its store id;** only the in-memory journal picks a
  random one. A defaulted id would change the key after a restart.

## Time

Time is a concept with a driver, `Timing [Subject]`, not an engine feature:

- Jobs with a Subject, a Topic (a value), and `scheduledFor`, unique
  subject and topic, so scheduling again replaces the time.
- `schedule(Subject, Topic, at: Time) : (Job)`, `cancel(Job)` (refuses
  JobNotFound), `due(Job) : (Subject, Topic)`, which removes the job and
  refuses JobNotDue when the flow's `now` is before `scheduledFor` (so a stale
  wakeup after rescheduling or cancelling does nothing).
- Queries `nextDue() : optional (scheduledFor)` and `dueBy(limit) : many
  (Job)`, ordered by `scheduledFor`; jobs due at the same moment come in a
  fixed order that means nothing (the engine's internal identity order),
  so delivery stays deterministic without giving identities an order.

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
- **A driver wakes only for its own concepts** (decided after the first
  build, 2026-12-09). A driver names the concept instances it watches, and
  a durable commit wakes it only if it changed one of them; otherwise every
  write would cost each driver a few read requests.
- **One bad item never stops the app.** A driver request that faults or
  answers an unexpected code is logged with its trace id, and the driver
  goes back to waiting, as HTTP keeps serving after a fault. A driver ends
  only when the writer stops; a driver that panics stops the app. After a
  fault a driver retries on a capped backoff (a quiet app would otherwise
  never wake it), keeps going with the rest of its batch, and steps past an
  item that keeps faulting.
- **Shutdown never waits on a stuck provider.** Drivers are joined with a
  deadline; past it the writer drains and syncs anyway, and the unresolved
  claim stays Attempting until its lease expires.

## First build (2026-12-09)

The forum expires sessions through Timing jobs and delivers mail through a
file provider (one delivery per key, every raw attempt logged). Choices made
in the build: one send in flight, a 60-second claim lease, a 10-second
provider deadline, failure reports scoped to the generation and the attempt,
and `MailGenerationExhausted` when a key's generation counter runs out.

Single-core forum benchmark, requests per second (median of three 10-second
runs; drivers off means no mail is delivered):

| Clients | Before | Drivers off | Drivers on |
| ---: | ---: | ---: | ---: |
| 1 | 247 | 269 | 188 |
| 10 | 562 | 527 | 554 |
| 50 | 580 | 533 | 541 |
| 100 | 533 | 567 | 495 |

Drivers off matches before, so the request path pays nothing. Drivers on
pays for delivering mail: each message costs a claim and a report commit and
the provider's three file syncs, on the same core. **Next:** delivery (about
20 messages per second) falls behind what the benchmark produces (over 100
per second at 10 clients or more). Claim several messages in one request,
send them concurrently up to the in-flight bound, and report them together.

**Concurrent delivery** ([task](tasks/mail-concurrency.md), 2026-12-09): the
mail driver runs eight senders by default, each claiming, sending, and
reporting through ordinary requests; group commit batches their syncs
(journal writes per sync rose from 1.8 to 4.8 at 100 clients). Single core,
median of three runs, per second:

| Clients | Requests before → after | Mail produced | Mail delivered before → after |
| ---: | ---: | ---: | ---: |
| 1 | 166 → 176 | 44 | 23 → 44 |
| 10 | 492 → 474 | 113 | 15 → 113 |
| 50 | 511 → 445 | 110 | 16 → 113 |
| 100 | 504 → 473 | 119 | 17 → 122 |

Delivery now keeps up with what the benchmark produces; the request rate
pays for delivering about seven times more mail on the same core.

Limits, stated rather than coded around: a provider enforces its own
deadline (the driver can't interrupt a blocking call, so a stuck provider
stops delivery until it returns). Restoring an older backup reuses the
identities handed out after the backup point, so a deduplicating provider
can drop a new message whose key it saw before, and mail sent after the
backup point may go out again; restore the journal and the provider's state
from the same stopped point, or start against a fresh provider account.

The driver loop, per-item backoff, and reply parsing are generic but live in
the forum's `drivers` module, next to `Timing`; they move into the driver
runtime, and `Timing` into a library, when a second app needs them.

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
