# Task: persistence, third review's fixes

Two fresh reviewers read the milestone at a9de57de. Opus: HAPPY (operations
items only). Astra: two upgrades that start and change what stored data
means. Answers, with reproductions, in
`/mnt/dev-temporary/sync-engine/scratch/review-persistence-3/answers/` and the
reviewers' scratch directories. Plan: `notes/engine/08-persistence.md`,
including the new "After the third review". Every fix gets the reviewer's
reproduction as a regression test that checks meaning after reopening (the
typed identity's kind, a stage query's answer), not only snapshot equality.

## 1. Compatibility, structurally (decided)

Replace the attribute-by-attribute comparison:

- The schema description records everything that bears meaning: for each
  block, which parameter supplies its identities (and that parameter's
  allowed origins); for each stage, the field that defines membership; nested
  stages and containment wherever they are declared; for each unique key, the
  declaration that owns each component field.
- The check maps the stored description through the declared aliases, then
  requires every stored declaration to be **identical** in the new
  description, except the two pure extensions (a classification's values may
  grow; an identity field's or parameter's allowed origins may grow). New
  declarations are allowed (a new required field on an existing block is
  not, as now). Optionality, collection, type, normalization, binding, stage
  definition, and concept identity must match exactly.
- **Added constraints are accepted and checked** (decided): a new unique key
  or a new containment rule over existing data is accepted; the full promise
  check on start verifies the data and refuses with the violations if it
  fails. Removing or relaxing one stays refused.
- Regressions: Astra's two upgrades (refused), nested containment (accepted
  and checked), the renamed base field under a subset's unique key
  (accepted), and every earlier compatibility test.

## 2. Smaller correctness

- `verify` and startup agree on a required singleton cleared by a record
  (the shared state check enforces the stored required bit).
- `dump` leaves room for its own envelope (a storable value 61 lists deep
  dumps); `dump --until` before the retained history says so.
- The log scan keeps only sequence, request, time, and trace.

## 3. Operating (decided: explicit creation)

- **A new store is created only when asked:** the forum starts on an
  existing store, or creates one only with an explicit setting (for example
  `FORUM_CREATE_STORE=1`); a missing or empty data directory without it
  refuses to start. Every start logs "created a new store at …" or "loaded
  the store at … through sequence N".
- **The forum README:** restore checks the restored directory with
  `verify --expect` (the sequence saved with the backup) before starting;
  the backup copies exclude `LOCK` and `*.pending`, are flushed to disk
  (`sync`) before being called done, and are retried when a snapshot runs
  during the copy; the damaged-record procedure first moves out the older
  generation when the damage is at or before the newest valid snapshot
  (Opus's case recovers through sequence 6, not 2); run the server under a
  supervisor that restarts it (`Restart=on-failure`) and gives it time to
  drain on stop.

## 4. Tests and size

- Adopt Opus's kill test with snapshots switched on (a small snapshot
  threshold, many kills), and a live backup during it.
- The file-server test harness respects `TMPDIR`.
- One load path for the file journal (applied as read); the in-memory path
  stays with the in-memory journal and the tests.
- Update the plan's start-up budget note in your report (not the notes):
  2.87 s for a million records; snapshots keep the log under 64 MB.

## Rules and done means

Follow `AGENTS.md`. No new dependencies. Don't commit, push, or edit
`notes/`. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
persistence and kill tests five runs in a row; the forum replay 410/411.
