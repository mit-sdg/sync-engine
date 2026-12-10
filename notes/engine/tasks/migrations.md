# Task: declared migrations

Build `notes/engine/12-migrations.md` (read it first; it is the design):
the `Migration` API (`rows`, `copy`, `set`, `stage`, `drop`, `now`), steps
registered when the store is opened, the schema history files written by
the code generator and the test that compares them, migrating at start
through the schema-transition path, and `verify --migrate`. No splits or
merges. No SSF or composition changes.

The forum is the first user: its schema history starts with the schema
before mail delivery (commit `07e009b3`, the parent of the drivers change)
as `0001` and today's as `0002`, with the Mailing step from the design. If
request keys changed the stored schema after that, add the file it needs.

## Tests that must pass

- A real forum data directory written by the build at `07e009b3` (kept as a
  fixture, small, with queued and sent messages and a deleted
  highest-numbered message) migrates: identities kept, unsent messages
  Queued, sent ones Sent with `sentAt`, the next identity allocated past the
  old high-water mark, and the fixture replay passing afterwards.
- A kill before the checkpoint is written, before it is published, and
  after: the next start shows either the old state or the new one and
  finishes the job; a second start doesn't migrate again.
- A step that produces an invalid row refuses the start naming the block,
  the identity, and the field, and leaves the files untouched. An old field
  neither copied nor dropped is refused; a changed block without a step is
  refused.
- A chain `0001` → `0003` for a store that skipped `0002`.
- `verify --migrate` writes nothing and prints counts per block and stage.
- A pending `after` run whose payload no longer decodes refuses the start.
- The schema-history test fails when the schema changes without a new file.
- The existing persistence and crash tests, five runs in a row.

Measure how long the migration takes on the synthetic million-row store.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
dependencies. Don't commit, push, or edit `notes/`. No legacy code.
Workspace tests, clippy with `-D warnings`, `fmt --check`, docs. Report what
you built, net lines, decisions you made, and the measurement.
