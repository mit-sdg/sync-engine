# Task: generating the app, review round 2

Follows `codegen-app-fixes.md` (merged as a63ccd4). Two fresh reviewers
(Astra, Sol) agree on most items; their reproductions are under
`/mnt/dev-temporary/sync-engine/scratch/review-codegen-app-2/` (answers in
`answers/`, probes in the reviewers' directories): turn each into a test.

## Correctness

1. **`without_reactions` takes the concept's generic parameter type,** so a
   user can be passed where Blog binds `Publishing.Item = Posting.Post`, and
   it commits. The direct API takes the app's identity types (as
   compositions do) and keeps the generated checks; a deleted post of the
   right kind still works for cleanup.
2. **A nested view moves an outer binding** on its first pass (`E0382`,
   Astra's `repeatedBody`). Ownership decisions follow the binding's scope,
   not the nested row's cardinality.
3. **Generated app methods collide with request names** (`request
   withoutReactions()`). One allocator for every public and internal
   generated name (`without_reactions`, `run_after`, `read_view`,
   `run_request`, …), with a compile test.
4. **Two requests at one address** both build; the registry uses the first.
   Make it a composition check error (the checker's job, a new `Kind` with
   its message in `messages`), covering explicit addresses and default
   names.
5. **Set equality inside rows and lists** compares in order. Equality (and
   hashing for `distinct`) follows the composition type recursively; derived
   Rust equality only where it means the same.
6. **Queries run after a recorded fault.** Every query boundary (composition
   calls, code-view handles, `without_reactions`) stops on a recorded fault
   before exposing a result, as action boundaries do.
7. **The debug sibling check** misses an explicit assignment of the current
   value (`Table::put` keeps only the difference) and flags disjoint
   collection edits on a required singleton (`Required::write` ignores
   `assigned`). Record explicit assignments apart from fields copied by a
   projected edit.

Not in this task: restoring pending `after` runs after a restart, and how a
payload's version changes when a trigger's fields are renamed. Both belong
to persistence (recorded in `notes/open-questions.md`).

## Plainer and faster

- Collection operations borrow (`count`, `in`, equality); a wire `set of`
  decodes in one order-keeping pass with a hash index.
- A `where` without `each` selects `Option<Case>`; invariant reaction inputs
  are computed and held once, not cloned per case; `after` payloads are
  cloned only at real ownership boundaries.
- Shared plumbing for the repeated call exits (`Call::Aborted` and
  `Call::Faulted` arms, 31 each in Blog) and the checked read path (12
  seven-line blocks), keeping custom refusal handlers visible at their call
  sites and the select/execute split explicit.
- Decide argument temporaries from the checked expression and its borrow
  needs, not by scanning rendered text for `?` or `flow`.
- One shared emitter for checked query forwarding (`direct.rs`,
  `views.rs`), and one for selection and skip handling in views and
  reactions.
- No module-wide `#[allow(dead_code, unused_variables)]`: emit only the
  helpers used, and mark intentionally unused parameters where they are.
- `is_public`-style checks against a fixed list compare without allocating.

## Rules and done means

As in `codegen-app-fixes.md`. Workspace tests, clippy with `-D warnings`
(the forum's generated app included), `fmt --check`, docs; snapshots
regenerated and reviewed.

## Report back

Each item: the change and its test; line counts of the generator and of
the Blog and forum generated apps, before and after.
