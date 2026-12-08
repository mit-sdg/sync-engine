# Round 29 · Opus 5.5 (condensed faithfully from its answer)

**Verdict:** keep "effects are concepts with drivers", with two changes: time is declared by the concept
that owns it (a small built-in the writer runs), not routed through a separate `Timing` concept; and
the delivery guarantee comes from the concept's stages, not an engine setting.

1. **Model: concepts with drivers.** The pending row is the outbox, typed, queryable, visible in the
   spec. Nothing is sent for a rolled-back flow; nothing promised is lost; outcomes are ordinary
   actions reactions can follow. Not effects in `after` runs (I/O in a flow; re-runs after a crash);
   not an engine outbox (untyped, outcomes invisible); not an effect primitive (the outbox plus new
   language). Cost: one concept per kind of effect, with stages; a driver per provider. The
   `due` → reaction → `dispatch`/`cancel` handshake only where eligibility can change after `send`.
2. **The spec must show** which actions only the outside world asks (compositions may react, never
   call; the checker refuses a call), which rows it acts on (a subset or stage), and when. Proposed
   spelling, words for a language round:
   ```text
   outside
     Pending Messages: delivered(message) or failed(message, reason)
     at expiresAt of Active Sessions: expire(session)
   ```
   Cancelling is leaving the subset; rescheduling is updating the time field. `Timing [Subject]` stays
   as a library concept for cross-concept timing, written with the same `at` line. The engine has one
   time feature: `at` lines.
3. **Guarantees from stages, per concept:** at least once (send Pending rows with the row identity as
   the idempotency key; duplicates bounded by the driver's in-flight limit) or at most once (an
   `attempt` step to `Attempting`, durable before sending; never resent automatically). Unknown after a
   crash: reconcile by key where the provider supports lookup; otherwise resend (at least once) or an
   `Unknown` stage. Retries, backoff, giving up are concept state (`nextAttemptAt` plus an `at` line);
   the engine owns only concurrency, timeouts, and rate limits.
4. **Time:** the due flow gets the writer's clamped `now` (≥ the stored time, which the row keeps).
   Missed rows fire once, late, in a deterministic order; periodic catch-up is the concept's choice.
   `app.run_due(now)` for tests, like `run_after`; no test sleeps. Holes: rows made due during a tick
   wait for the next one; a failed due flow is recorded like a failed `after` run and held back until
   its time field changes or a restart.
5. **Engine:** timers on the writer (an ordered index per `at` line; the queue wait becomes a timeout to
   the earliest due row). Drivers are std threads supplied by the server's `main`, a small trait; they
   read their own concept's ready rows through the parallel-read path, wait until durable ≥ the read's
   watermark, then act; the sync wakes only the drivers whose concepts changed. Bounded in flight;
   reports through `WriterHandle`, never dropped; shutdown stops new effects, gives in-flight ones a
   deadline, then drains. Tests: no drivers behaves as today; generated entry points report scripted
   outcomes; a fake driver records calls.
6. **First step:** `at expiresAt of Active Sessions: expire(session)` in Sessioning, and Mailing with a
   driver whose provider appends `(key, message)` to a file. Kill tests: every durable message appears
   at least once, none for a rolled-back flow, duplicates within the in-flight limit, expired sessions
   removed after restart; the fixture replay unchanged with `run_due` explicit; one test per stage of
   the at-most-once variant. Unhappy with: a driver touching another concept; an effect from state not
   yet durable; timers by scanning all rows or a thread per row; retry policy in engine configuration;
   a spec that hides which actions the outside world asks; any test needing real time.
