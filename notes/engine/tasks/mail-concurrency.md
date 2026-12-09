# Task: concurrent mail delivery

The forum's mail driver sends one message at a time, each waiting for its own
claim and report commits and the provider's syncs. It delivers about 20
messages a second while the single-core benchmark produces over 100 at 10
clients or more (`notes/engine/10-effects-and-drivers.md`, "First build").
Make delivery keep up without changing SSF, the compositions, or Mailing.

## Decided

- **Several sends at once.** The mail driver runs up to N sends concurrently
  (N set when the driver is built; default 8). One thread finds work with the
  pending-mail request (identities, fixed pages, the cursor rules as today)
  and hands identities to N sender threads; each sender claims, sends, and
  reports through the same ordinary requests as today. Concurrent claims and
  reports reach the writer together, so group commit batches their syncs; no
  batch actions are added.
- **The claim still decides.** Two senders can never both send one
  generation: a claim that loses answers NotClaimable, as now. The per-item
  backoff for faulting items is shared by all senders.
- **Providers are shared.** `MailProvider::send` takes `&self`, and providers
  are `Send + Sync`. The file provider takes its spool `LOCK` once, when it
  is built, and holds it for its lifetime, instead of per send.
- **Shutdown is unchanged:** stop claiming, let in-flight sends report within
  the deadline, then the bounded join.

## Tests that must pass

- With N senders and many queued messages, each generation is delivered once
  (no crash), and raw attempts never exceed deliveries plus interrupted
  sends.
- A slow provider call holds one sender; the others keep delivering.
- The existing driver, persistence, and crash tests, five runs in a row.

## Measure

Single core, at 1, 10, 50, and 100 clients: requests per second with drivers
on, mail produced, and mail delivered per second, before and after (median
of three runs, same seed). Report whether delivery keeps up and, if not,
what limits it.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
dependencies. Don't commit, push, or edit `notes/`. No legacy code. Workspace
tests, clippy with `-D warnings`, `fmt --check`, docs. Report what changed,
net lines, and the measurements.
