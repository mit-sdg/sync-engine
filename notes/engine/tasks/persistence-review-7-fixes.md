# Task: persistence, seventh review's fixes

The final confirmation (Astra, at 192d469f) passed both of round six's fixes
and found one more case and one refusal; reproduction in
`/mnt/dev-temporary/sync-engine/scratch/review-persistence-7/` (the
reviewer's `review_five.rs`, line 462). Plan: `notes/engine/08-persistence.md`
("After the fifth review": what is acknowledged is what reloads).

1. **The round trip needs both checks.** `encode_stored` (crates/engine/src/wire.rs)
   now compares only stored forms, so a value type whose *encoder* normalizes
   (`"Ada"` stored as `"ada"`) passes and reloads changed; before, typed
   equality alone let a type with a loose `PartialEq` through. Acknowledge
   only if **both** hold: the decoded value equals the original (`T:
   PartialEq`; value types are already `Eq`, decision 7) **and** the
   re-encoded stored form equals the original's. Rows, singletons, and
   pending `after` payloads. Regression tests for both kinds of value type,
   checking the value after reopening.
2. **A pending payload field's allowed identity origins may grow,** as
   everywhere else (a pure extension); keep refusing a narrowing.

Follow `AGENTS.md`; no new dependencies; don't commit or edit `notes/`.
Workspace tests, clippy with `-D warnings`, `fmt --check`; persistence and
kill tests five runs in a row; the forum replay 410/411.
