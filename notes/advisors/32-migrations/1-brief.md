# Round 32: declared migrations

Answer only, no edits. You may read the repository at /home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon
(branch rust-engine). Background: `notes/engine/08-persistence.md` ("Decided (1)": additive changes; "After
the third review": structural compatibility, pure extensions, relaxations refused "until declared migrations
exist"; "Not in this version"), `crates/persistence/FORMAT.md` (the stored schema description),
`crates/codegen/src/persistence.rs` (how a concept describes its stored shape), `notes/engine/10-effects-and-drivers.md`
and `notes/engine/11-request-keys.md` (the newest stored state), and `notes/ssf/introduction.md` (what SSF
declarations mean).

## Where we are

State lives in memory; every commit journals its change set; a start loads the newest snapshot, replays the
log, and runs the full promise check. Each file records the schema description it was written with. A start
accepts the stored schema only if it reappears identically in the app's (through declared aliases for
renames), except additions (a new concept, set, subset, singleton, optional field) and pure extensions (a new
classification value; an identity field accepting more kinds). Everything else (a removed field, a new
required field, a type change, a relaxed promise, a restructured concept) refuses to start, and the only
remedy is to recreate the store, losing its data.

That already bit us. Building mail delivery changed the forum's Mailing from

```text
a set of Messages with
  a unique Key, a Recipient, a Subject, a Text, an Html, a createdAt Time
  an optional sentAt Time
```

to messages with a `Generation`, an `attempts Count`, and `a Stage that is Queued, Attempting, Sent, or
Failed`, where Sent messages have a `sentAt Time` and Failed ones a `reason` and a `retryAt`. Every existing
forum store must be recreated.

## The question

How should an app declare a change the additive rule refuses, so that the start turns the old state into the
new one correctly, atomically, and checkably, with as little for the developer to write as possible?

## Please answer

1. **The model:** Rust functions from old rows to new rows; a migration flow written in the composition
   language against the old and new state; a small declarative vocabulary (drop a field, default a new
   required field, map a field into a stage); or a mix? What does the developer write for the Mailing
   change above, in full?
2. **Old types:** how does migration code see the stored rows of a schema the app no longer declares
   (generated types from the old spec kept in the repository, untyped wire values, something else)? How
   are several releases chained (v1 → v2 → v3) when a store skips versions?
3. **When and how it runs:** on start, before serving; all or nothing; the full promise check afterwards;
   a fresh snapshot so no log spans two schemas; what happens to pending `after` runs, request-key
   records, and driver work (claims, leases) across a migration; how long a large store may take.
4. **Safety:** backups before migrating, a dry run (`verify --migrate`?), what is refused even with a
   migration, and how identities (never reused, never chosen) survive a migration that splits or merges
   sets.
5. **The smallest first step** that would let the Mailing change above keep its data, the tests that would
   convince you, and what would make you unhappy.
