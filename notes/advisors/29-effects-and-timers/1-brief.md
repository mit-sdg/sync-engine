# Round 29: effects outside a flow (timers and outgoing messages)

Answer only, no edits. You may read the repository at /home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon
(branch rust-engine). Background: `notes/compositions/02-language.md` (`after` reactions, "Delivery"),
`notes/engine/06-running-compositions.md` ("after runs"), `notes/engine/08-persistence.md`,
`notes/engine/09-group-commit-and-parallel-reads.md` (the release rule, the writer, `WriterHandle`), and
an earlier, never-adopted sketch in `notes/archive/first-draft-design.md`, "The outside world as
concepts".

## Where we are

Flows are serializable transactions on one writer; reads run in parallel. Every committed change set is
journaled; an answer is released only once everything it saw is durable. An `after` reaction runs in
its own flow after the triggering commit, at most once (its writes and its removal commit together;
a failure is recorded, never retried). Nothing yet talks to the outside world: the forum's Mailing
concept only queues messages, sessions expire only when read, and there are no timers. Inputs from
outside are requests (HTTP, a command line, tests).

## The question

How should the engine and the languages support (1) **effects** on the outside world (send an email,
call a payment or chat service) and (2) **time** (do something at or after a stored time: expire
sessions, remind, retry later), so that a crash never sends for a flow that rolled back, never loses
an effect that was promised, and duplicates are bounded and stated?

## A starting proposal (the earlier sketch, adapted)

- **Effects are concepts with drivers.** An action records the intent as a row in the concept's state
  (`Mailing.send(...) -> message`, pending) inside the flow. A **driver** (Rust code owned by that
  concept, running outside the writer) sees the row only once it is **durable**, performs the effect,
  and reports by asking the concept's own action (`Mailing.delivered(message)` or
  `Mailing.failed(message, reason)`), which starts a new flow through `WriterHandle`.
- **Delivery is at least once,** with the intent row's identity as the idempotency key passed to the
  provider; a pending row survives a crash and is retried after restart.
- **Time is a concept too:** `Timing` stores scheduled rows; its driver asks `Timing.due(job)` at the
  stored time, and reactions do the rest (expiry sweeps, reminders, backoff). The engine has no other
  timer feature.
- A driver reads and writes only its own concept; decisions that need other concepts are reactions
  around its actions (for example eligibility checked by a reaction to `Mailing.due`).

## Please answer

1. **The model:** concepts with drivers, or something else (an engine-level effect primitive, effects
   in `after` reactions, an outbox the engine owns)? Why, and what does each cost a spec writer?
2. **The spec:** how should a `.concept` file say that an action is performed by the outside world,
   or that something happens "at" a time? What must a reader of the spec see?
3. **Guarantees:** at least once with idempotency keys, at most once, or a choice per concept? What
   happens to an intent whose outcome is unknown after a crash (the provider accepted, we never
   recorded it)? Retries, backoff, giving up: state in the concept, or engine policy?
4. **Time semantics:** the `now` a due flow gets; timers missed during downtime (fire once late, or
   catch up each); how this meets the clamped clock and deterministic tests (the fixture harness runs
   `after` explicitly today).
5. **The engine:** where drivers run, how they learn of durable rows (a subscription on the durable
   sequence?), backpressure, shutdown, and how tests replace them.
6. **What is the smallest first step** that proves the design (one effect and one timer), and what
   would make you unhappy with it?
