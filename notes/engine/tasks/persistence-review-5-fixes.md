# Task: persistence, fifth review's fixes

A confirmation round (Astra, at ae0ce735) passed most of round 4's fixes and
found four problems; its answer, with reproductions, is in
`/mnt/dev-temporary/sync-engine/scratch/review-persistence-5/` (the
reviewer's directory). Plan: `notes/engine/08-persistence.md`. Each fix gets
the reproduction as a regression test that checks the value after
reopening.

1. **What is acknowledged is what reloads** (decided). A value type whose
   decoder normalizes (the `Name` codec lowercases) can be constructed in
   code without normalizing, so the live value (`"Ada"`) differs from what
   replay decodes (`"ada"`). Before acknowledging, every written row,
   singleton, and pending `after` payload must survive encoding and
   decoding unchanged; if not, the flow faults with a message naming the
   value type and field (a value type that does not normalize its own
   constructions is a bug to fix in that type). Keep the check cheap.
2. **Pending `after` payloads are part of the stored schema:** their fields'
   value types and normalization versions are recorded, so an upgrade that
   changes a pending payload field's normalization is refused (the queue's
   row is described as empty today).
3. **Members mentioned only by stored references** are included when an
   implicit parameter set is materialized (a teacher referenced only by
   `People.mentor` no longer blocks adding an optional field to
   `Teachers`).
4. **Implicit subset keys are checked against the parent parameter's
   allowed origins** at commit and at load (a student identity can no
   longer join `Active Teachers`).

## Rules and done means

Run every build and test restricted to cores 8–15 (`CARGO_BUILD_JOBS=8
taskset -c 8-15 …`): a benchmark measures on cores 0–7. Follow `AGENTS.md`.
No new dependencies. Don't commit or edit `notes/`. Workspace tests, clippy
with `-D warnings`, `fmt --check`, docs; persistence and kill tests five
runs in a row (on cores 8–15); the forum replay 410/411.
