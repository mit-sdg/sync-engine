# Task: identity analysis, review fixes

Follows `composition-identity-hints.md` (merged as 4cd6db8). Two independent
reviews (Opus, Astra) found the fixes below; their probe inputs are under
`/mnt/dev-temporary/sync-engine/scratch/review-identity-hints/` (`opus/probes/`,
`codex/case*`). Turn each probe into a test.

## Must fix

1. **Cases run one after another.** A reaction selects all its cases (its
   `where`), then runs `then` once per case, so a later case's `then` runs
   after the earlier cases' writes (and what they set off). A member found
   in `where` must not survive those writes. The same holds between the
   iterations of a `for each` body, but not before its filter: the list is
   read and filtered once, before the body runs (section 6), so the body's
   writes must not invalidate the filter (today it warns falsely). One rule
   for both: select, then apply the body's possible writes before analysing
   a body that may have run before.
2. **List elements in order.** In `[a, f(…)]`, a write while evaluating a
   later element invalidates the members of earlier ones, as a later
   argument already does for earlier arguments.
3. **Count call sites, not actions.** "and N calls in the reactions it sets
   off" counts distinct call sites (the forum's purge has 15; two calls of
   `Resolving.clear` count twice).
4. **Tests for every path that changes a result.** Today deleting any of
   these keeps the suite green: sibling writes, `for each` writes,
   per-argument writes, the trigger input dropping the action's own members,
   `after` reactions clearing members, trust recorded in reactions, a view
   summary's exclusions (`view notPost(target)` = `not (target is a
   Posting.Post)`), and the join that gains a test from the other path's
   exclusion; also the fixture's `or` in reverse order (`target is an
   Announcements.Post or reviewablePost(target)`).
5. **The answer shorthand has one owner.** `answer (account.username)` is
   the call-argument naming rule; the grammar should not rewrite it.
   `Answer::Fields` holds arguments and the checker reuses the argument
   rule. `answer (now)` gets a message better than "This is not a step."
6. **`ConditionNotFound` decided in one place.** The checker collects the
   candidate warnings it already sees; the flow analysis returns the trusted
   (site, part) pairs (none when there is a reaction cycle); `check.rs`
   filters once. No checker type crosses into `flow`; record trust only for
   query calls.
7. **A simpler call tree.** Analyse `when` reactions at the call, in the
   order they run, carrying the entries whose first call is being followed;
   queue `after` reactions with a copy. This replaces the recorded tree and
   its second walk (`TriggeredBy`, `Call`, `Calls`, `pending`, `parent`).

## If cheap; otherwise a test that records the gap

- A named lookup proves membership as the call does: `details =
  Posting.postDetails(post) otherwise none` then `exists details`.
- `first(…)` keeps the membership of the row it picks; `distinct` keeps the
  list's.
- A member passed into a condition view does not quiet the view's own
  `NotFound` (trust depends on the caller). Record it; don't build it.

## Rules and done means

As in `composition-identity-hints.md`: `AGENTS.md`, no new dependencies,
stay in `crates/composition` and `fixtures/compositions`, don't commit or
edit `notes/`; workspace tests, clippy with `-D warnings`, `fmt --check`,
and docs pass. The forum's compositions (`example-apps/forum/`) must still
check with no diagnostics; report any change in its `Forum.flow`.

## Report back

Each item: what changed, the test that covers it; line counts before and
after for `flow/identity*` and `check/effects.rs`.
