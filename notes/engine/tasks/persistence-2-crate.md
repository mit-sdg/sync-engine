# Task: persistence step 2, the `persistence` crate

Plan: `notes/engine/08-persistence.md` (approved; read it all, especially
"On disk", "Starting", "One process at a time", "Backups and inspection",
and "Tests that prove it"). Step 1 gave the engine change sets, snapshots,
loading with a full promise check, schema descriptions, the `Journal`
trait, and the shared strict JSON codec; build on those, never on an app's
generated names.

The bar: **stable, minimal, very robust.** No acknowledged write is ever
lost or half applied; a crash at any moment leaves data that loads; the
only automatic repair is truncating a torn final record.

## What to build

1. **A file journal** implementing the engine's `Journal` for a data
   directory: `LOCK` (an exclusive `File::try_lock` held for the process's
   life, taken before anything is read); log segments `log-<seq>` of frames
   `[length][checksum][sequence][payload]` with CRC32C (written by hand,
   about 30 lines, tested against known vectors) covering length, sequence,
   and payload; the payload a change set in the strict JSON codec; one
   `fdatasync` per appended record before `record` returns.
2. **Headers:** every segment and snapshot starts with the format version, a
   store id (random, made when the store is created), and the schema
   description.
3. **Snapshots** `snap-<seq>`: written to a temporary file, synced, renamed,
   and the directory synced; each starts a new segment. Taken when asked by
   the host (the forum asks daily and after every N MB of log; step 3), and
   after any start that accepted a schema change. Old files: keep the
   current and the previous generation, delete older ones only after the
   new snapshot is durable.
4. **Opening** (recovery), exactly as "Starting" says: newest snapshot whose
   checksum passes (else the previous, replaying the longer log); segments
   in order with no sequence gaps; a damaged final record of the last
   segment is truncated (and the truncation synced) with a warning; any
   other damage, a gap, a file from another store, or an incompatible schema
   refuses to open with an error naming the file, offset, and sequence. The
   engine's full promise check runs on the loaded store. A new or renamed
   file is followed by a directory sync.
5. **Failure:** an append or sync error is returned to the engine, which
   stops the app (step 1); the journal never retries a failed sync.
   **Typed errors:** step 1's `Journal` returns `String` errors; replace
   them with a typed error in the engine (a stable kind for each case:
   locked, input or output failed, corrupt with file, offset, and
   sequence, another store's file, an incompatible schema with the
   differences, a broken promise after loading) and use it throughout.
6. **Inspection:** a small binary, `persistence` (or a subcommand the forum
   can call), reading a data directory without the app's code: `dump` (the
   state as JSON, now or `--until <seq>`), `log` (each flow's sequence,
   request name, time, trace id), `verify` (checksums, sequence, store id,
   completeness; says what is missing from a copied backup). It opens files
   read-only.
7. **Permissions:** data files and snapshots are created readable only by
   their owner.

## Tests

- **Crash points** through a small file-layer seam (one trait, justified by
  these tests): cut the last record at every byte offset; drop writes that
  were never synced; crash during first creation, snapshot writing, rename,
  directory sync, and old-file removal. Each must open with every
  acknowledged record present and nothing half applied.
- **Corruption:** a flipped bit in a middle record, a sequence gap, a damaged
  snapshot (falls back to the previous one with the longer log), a file from
  another store: each refuses (or falls back) with a precise message.
- **Lock:** a second open of the same directory, in another process, is
  refused.
- **Backups:** copy the directory while records are being appended; the
  copy opens (its torn tail truncated) and `verify` reports it; `--until`
  restores to a sequence.
- **Round trip:** the forum's 411-step replay with the file journal in a
  temporary directory; reopen at random steps; the answers match an
  uninterrupted run.

## Rules and done means

Follow `AGENTS.md` (`#![deny(clippy::unwrap_used, clippy::expect_used,
clippy::panic)]`). No new dependencies (the lock and files from the standard
library; JSON through the engine's codec; randomness for the store id
through what the workspace already uses). One public entry point. Don't
commit, push, or edit `notes/`. Workspace tests, clippy with `-D warnings`,
`fmt --check`, docs; crash and corruption tests pass five runs in a row.

## Report back

The public surface as written, the file format with an example record (as
bytes and as JSON), line counts by module, the test list, and judgment calls.
