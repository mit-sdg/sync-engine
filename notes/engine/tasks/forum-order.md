# Task: the forum's orders come from its state

Decided by the lead designer's rules (2026-12-10): a `set` has no order and
identities carry none (`notes/ssf/introduction.md`, section 3). Several forum
queries promise an order on a `set`, and their implementations sort by
identity to keep it. Since `b2821959`, lookups on a `seq` come back in its
order, so these concepts can say what they mean.

## What to change

1. **Sets that promise an order become seqs,** appended in creation order:
   - Posting's Posts
   - Reacting's Reactions
   - Subscribing's Subscriptions
   - Notifying's Notifications
   - Tracking's Registrations

   Their queries follow the seq: iterate it or use its lookups (both in seq
   order). Where a query orders by a time, use a stable sort by the time, so
   ties follow the seq. Reword the query descriptions in those terms, for
   example "newest first; among posts created at the same time, the later one
   first", replacing "breaking ties by later record".
2. **Conversing** (already seqs) breaks ties by identity; use the seq's order
   instead (a stable sort over the seq).
3. **Remove every identity sort that stands in for an order the spec
   promises.** Keep one only where the spec leaves the order open and output
   must still be deterministic (Profiling's ties between equal display names,
   Linking's write order), and say which you kept.
4. **Tracking's** "Rule: unread items follow registration order; Tracking
   records no timestamps." only restates the structure once Registrations is
   a seq: remove it. Leave every other `Rule:` line alone (another decision
   is pending).
5. **Schema 0007 and its migration.** Existing members have no order but
   their identities, so the migration orders each new seq by identity, once.
   If the declared steps (`notes/engine/12-migrations.md`) can't express "a
   set becomes a seq", add the smallest step that can, in the engine, with a
   test. Add a fixture store for the step's retry test as the others do.
6. Regenerate `Forum.flow` and `client.ts`; the HTTP API stays the same.

## Rules and done means

- Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new dependencies.
- Don't commit, push, or edit `notes/`. No benchmarks; report anything you
  expect to change their numbers.
- **Done means:** the workspace tests three runs in a row (the shuffle must not
  be lucky), clippy with `-D warnings`, `fmt --check`, and docs.
- **Report:** each concept changed, the identity sorts removed and kept, the
  migration, and net lines.
