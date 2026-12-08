# Task: persistence, sixth review's fixes

A confirmation round (Astra, at 4513e364) passed round five's fixes and found
two issues; reproductions in
`/mnt/dev-temporary/sync-engine/scratch/review-persistence-6/` (the
reviewer's directory, `review_five.rs`). Plan: `notes/engine/08-persistence.md`
("After the fifth review"). Each fix gets the reproduction as a regression
test that checks the value after reopening.

1. **The round trip compares what is stored, not typed equality.** A value
   type whose `PartialEq` is case-insensitive let `"Ada"` pass and reload as
   `"ada"`. Before acknowledging, re-encode the decoded value and require
   the stored representation to equal the original's (for rows,
   singletons, and pending `after` payloads).
2. **A pending payload's classification may gain values,** as everywhere
   else (a pure extension): accept a superset of a classification's values
   in pending payload fields, nested ones included; keep refusing
   normalization changes.

Run every build and test restricted to cores 8–15 (`CARGO_BUILD_JOBS=8
taskset -c 8-15 …`). Follow `AGENTS.md`; no new dependencies; don't commit
or edit `notes/`. Workspace tests, clippy with `-D warnings`, `fmt --check`;
persistence and kill tests five runs in a row; the forum replay 410/411.
