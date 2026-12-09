# Round 30 · Opus 5.5 (condensed faithfully from its answer)

**Verdict:** yes, drivers deliver ordinary requests, with two changes: a driver claims an attempt with a
write request before it sends, and exposure is default-deny (each transport serves only what its
configuration lists).

1. **Requests hold up.** A request already runs an action plus its reactions as one flow, and the
   release rule already means a driver sees only durable rows; direct action calls would duplicate both.
   What breaks as written: two polls can return the same pending row (fix: `mail claim(message)` moves
   Queued to Attempting, and the driver sends only after that answer is released, one more sync per
   message); reports are retried after a crash or timeout, so a second `mail sent` must answer success,
   not a refusal; driver requests have no session, so exposure is the only guard; pending reads must
   take a limit, oldest first.
2. **Exposure by transport configuration,** never the language or a naming rule. HTTP serves only the
   requests in its contract (the Rust builder) and `client.ts` holds only those; drivers register their
   addresses in the same app builder. Startup errors: an address both served by HTTP and claimed by a
   driver; a request belonging to no transport unless listed as test-only. A naming rule is fragile:
   one typo exposes "fire timer" to the internet.
3. **One facility:** `durable.wait_past(seq, deadline) -> Advanced(seq) | Deadline | Stopping`, a
   condition variable on the durable sequence. The mail driver waits for Advanced and re-reads pending
   rows (O(pending) per write; filter by concepts touched later). The timing driver reads
   `Timing.nextDue()` and waits for that time or a change. Drivers read the app's clock source, never
   `Instant::now`; tests inject the clock and call `driver.step()`. Backpressure: bounded sends in
   flight; claims and reports are blocking sends into the bounded writer queue, never dropped; the
   backlog is the pending rows. Shutdown: Stopping wakes every driver; stop claiming; in-flight sends
   get a deadline and report; join drivers; then the writer drains and syncs. Attempting rows left
   behind are reclaimed after a lease.
4. **Ship first.** `Timing [Subject]`: Jobs with a Subject, a Topic (a value), and `scheduledFor`,
   unique (Subject, Topic) so scheduling again replaces the time; `schedule(Subject, Topic, at) : (Job)`,
   `cancel(Job)` refusing JobNotFound, `due(Job, at) : (Subject, Topic)` removing the job (no growing
   history) and refusing JobNotDue when `at < scheduledFor`; `nextDue() : optional (scheduledFor)`,
   `dueBy(at, limit) : many (Job)` ordered by `scheduledFor` then identity. Mailing: stages Queued,
   Attempting (attemptedAt, attempts), Sent (sentAt), Failed (reason, retryAt), Unknown; `claim` refuses
   NotClaimable, and an Attempting row older than a lease is claimable again; `markSent` idempotent;
   `markFailed(reason, retryAt)` where the concept decides retry or give up; `markUnknown` only for
   providers where a duplicate is unacceptable. The idempotency key is store id + message identity + an
   enqueue generation (re-enqueue after delivery must send again; a fresh store reuses `~17`). Crash
   after acceptance: the row stays Attempting until the lease expires, then is reclaimed and resent with
   the same key; a deduplicating provider absorbs it; plain SMTP gives at least once with duplicates
   bounded by the sends in flight, said in the principle.
5. **First step:** a mail driver whose provider is a file that deduplicates by key and logs every raw
   attempt, and session expiry through Timing. Tests: kill after acceptance before `markSent` (one
   delivery per key; raw attempts at most in-flight + 1); kill after claim before send (still
   delivered); a rolled-back flow never reaches the provider; re-enqueue after delivery sends again with
   a new key; a missed timer fires once, in order, with the clamped `now`; a duplicate `mail sent`
   answers success; HTTP 404 for `mail sent`, absent from `client.ts`, startup refuses a configuration
   exposing a driver address; fixture replay still 410/411 with the clock advanced and drivers stepped
   explicitly; no test sleeps. Unhappy with: drivers calling actions directly, driver addresses
   reachable from clients, a key without the generation or the store id, polling on a fixed interval,
   unbounded pending reads, a refusal meaning "already done".
