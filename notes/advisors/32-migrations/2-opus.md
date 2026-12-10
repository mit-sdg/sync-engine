# Round 32 · Opus 5.5 (condensed faithfully from its answer)

**Verdict:** small Rust steps over the stored rows, handed over as untyped, name-keyed `Value`s and checked
against both schemas; everything the additive rule accepts, and every unchanged block, carried over
automatically; only changed blocks hand-written; no new language.

1. **The model.** Not a composition-language migration (a second surface; reactions must not run), not a
   declarative vocabulary (mapping an optional field into a stage is where it grows syntax). The engine
   copies unchanged blocks and identity counters and refuses a step that leaves a changed block unmapped.
   The Mailing step:
   ```rust
   pub const STEPS: &[Step] = &[Step { from: "0001", to: "0002", run: mail_delivery }];

   fn mail_delivery(m: &mut Migration) -> Result<()> {
       m.rows("Mailing.Messages", |old: &Row, new: &mut Row| {
           new.copy(old, ["Key", "Recipient", "Subject", "Text", "Html", "createdAt"])?;
           new.set("Generation", 1)?;
           new.set("attempts", 0)?;
           match old.get("sentAt") {
               Some(at) => new.stage("Stage", "Sent", [("sentAt", at)]),
               None => new.stage("Stage", "Queued", []),
           }
       })
   }
   ```
   Registered with `Journal::open(dir, schema).migrations(migrations::STEPS)`. Checks: every name read
   exists in the old description; each new row decodes as the new schema's typed row (errors name the
   block, identity, and field); an old field neither copied nor `old.drop("…")` is an error.
2. **Old types and chains.** No generated types for old schemas (compile time forever). A tracked schema
   history in the repository (`schema/0001.json`, …) produced by `codegen schema`; a snapshot test fails
   when the current schema differs from the newest file, so a non-additive change without a step fails at
   build time. The stored description must equal a history file up to additive changes; steps apply in
   order, each output checked against the next file; an additive gap is an identity step; a store older
   than the oldest kept step refuses.
3. **When and how.** Load and replay under the old schema; migrate in memory; full promise check; write a
   fresh snapshot under the new schema (rename, directory sync); then the startup flow and serving. A crash
   before the rename reloads the old state and migrates again, so steps are deterministic (`m.now()` is
   the last committed time; no randomness). Old files kept as the previous generation. Pending `after`
   runs whose trigger shape changed refuse the start (drain first); request-key records kept unchanged;
   driver claims and leases are rows, mapped like any other. Log progress per block; measure on the
   million-row store.
4. **Safety.** The previous generation kept automatically; `store backup` before deploys; restoring with
   the old binary works. `verify --migrate`: every step in memory plus the promise check, row counts per
   block and stage before and after, nothing written. Identities never chosen or renumbered; counters
   copied. Splits: rows moving to a new set get fresh identities from `m.insert(block)` and every reference
   is rewritten (the promise check catches misses); merges: the merged set declares both origins as
   aliases. Refused even with a migration: reusing an identity or lowering a counter, reassigning an
   origin, a step reading concept code or running reactions.
5. **First step:** `rows`, `copy`, `set`, `stage`, `drop`, `now`; the history files and snapshot test;
   migrate at start then a fresh snapshot; `verify --migrate`. Tests: a real v1 forum data directory (from
   the commit before mail delivery) migrates with identities kept, unsent Queued, sent Sent with `sentAt`,
   and the fixture replay passes; kills before the snapshot, before the rename, after the rename; a second
   start doesn't migrate; an invalid row refuses naming block, identity, and field, files untouched; an
   unread field without `drop` refused; a chain 0001 → 0003 skipping 0002; the dry run writes nothing; a
   changed pending payload refuses the start. Unhappy with: generated types for old schemas, migrations
   running reactions or reading the clock or randomness, renumbered identities, a migration as one giant
   log commit instead of a snapshot, a non-additive change the build doesn't catch.
