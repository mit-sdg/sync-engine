# Task: persistence, fourth review's fixes

The verification round at 40439a80/3522bf32: Opus HAPPY for the forum's data
as shipped; Astra found edge cases. Answers, with reproductions, in
`/mnt/dev-temporary/sync-engine/scratch/review-persistence-4/answers/` and
the reviewers' scratch directories (`codex-independent/`, `opus-tests/`).
Plan: `notes/engine/08-persistence.md`. Every fix gets the reproduction as a
regression test that checks meaning after reopening.

## Must fix

1. **No snapshot during an upgrade's first-commit window** (both reviewers):
   `Persistence::checkpoint` refuses (an error value) while the store still
   awaits its first commit after a schema change (or performs that commit
   itself); a snapshot is never labeled with the old schema while holding
   new-schema data.
2. **An alias may not rebind a surviving declaration** (Astra): resolve
   containment endpoints to their defining declarations; an alias whose old
   name still exists in the new schema is refused (Astra's `Late` →
   `Punctual` case).
3. **A parameter row's key is checked against the parameter's allowed
   origins** before acknowledgement, and at `verify` and load (Astra's
   teacher bound as a student).
4. **Origin registration uses the same longest-prefix rule as the
   compatibility check** (Astra's combined `Shelf → Catalog` and
   `Shelf.Items → Catalog.Books` with a new `Catalog.Items`).
5. **Adding an optional field to an implicit parameter set keeps its
   implied base memberships** (Astra's `Active Teachers`), with the new
   field absent.

## Smaller

- Normalization entries only for value types reachable from stored fields
  (removing an action whose input type is used nowhere in state, or bumping
  such a type, is no longer refused).
- A new collection field (a set or sequence) on an existing block is
  accepted as additive, starting empty (decided).

## Rules and done means

Follow `AGENTS.md`. No new dependencies. Don't commit, push, or edit
`notes/`. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
persistence and kill tests five runs in a row; the forum replay 410/411. A
benchmark is running on this machine: keep heavy test runs short and say
when you run the kill tests.
