# Declared migrations

Decided 2026-12-10 with the advisory board (round 32), for the lead
designer to comment on. Nothing here changes SSF or the composition
language.

## The problem

A start accepts a stored schema only if it reappears in the app's
unchanged, apart from additions and pure extensions
([persistence](08-persistence.md)). Anything else (a removed field, a new
required field, a type change, a relaxed promise, a restructured concept)
refuses to start, and the only remedy was to recreate the store. Building
mail delivery hit this: the forum's Mailing went from `an optional sentAt
Time` to a generation, an attempt count, and a classification with stage
fields, and every forum store had to be recreated.

## What the developer writes

A **step** per release that changes stored shape, in Rust, over the rows of
the blocks that changed. For Mailing:

```rust
pub const STEPS: &[Step] = &[Step { from: "0001", to: "0002", run: mail_delivery }];

fn mail_delivery(m: &mut Migration) -> Result<()> {
    m.rows("Mailing.Messages", |old: &Row, new: &mut Row| {
        new.copy(old, ["key", "recipient", "subject", "text", "html", "createdAt"])?;
        new.set("generation", 1)?;
        new.set("attempts", 0)?;
        match old.get("sentAt") {
            Some(at) => new.stage("stage", "Sent", [("sentAt", at)]),
            None => new.stage("stage", "Queued", []),
        }
    })
}
```

The app passes its steps when it opens the store. Everything else is
carried over by the engine: unchanged blocks, identities (a row keeps its
identity), identity counters, and whatever the additive rule already
accepts.

- **Old rows are untyped,** name-keyed wire values, checked against the
  stored schema description; no Rust types are generated for old schemas.
- **New rows are checked** by decoding them as the current schema's rows;
  a wrong type or a missing required field names the block, the identity,
  and the field.
- **Nothing is dropped silently:** an old field a step neither copies nor
  marks with `old.drop("…")` is an error, and so is a changed block the step
  doesn't map.
- **Steps are deterministic:** `m.now()` is the last committed time; no
  randomness, no wall clock, no concept code, no reactions.

## The schema history

The app keeps its stored-schema history in the repository
(`schema/0001.json`, `0002.json`, …), written by the code generator. A
test fails when the current schema differs from the newest file, so a
change is noticed at build time: an additive change just adds a file; a
change that isn't additive needs a file and a step. A store whose schema
matches an older file (up to additive changes) runs the steps from there
in order (a store that skipped releases runs the chain in memory), each
step's output checked against the next file. A store older than the oldest
step kept refuses with a message.

## At start

1. Load and replay under the stored schema (replay needs no app code).
2. Run the steps in memory.
3. Run the full promise check on the result.
4. Publish the new state as one checkpoint under the new schema, through
   the store's existing schema-transition path, so a crash leaves either
   the old state or the new one, and the next start finishes the job. A
   migration is never a stream of ordinary commits.
5. Only then run the startup flow, drivers, and serving.

The old files stay as the previous generation, so restoring with the old
binary works until the operator removes them. A second start doesn't
migrate again. `verify --migrate` runs the same steps and checks without
writing anything and prints row counts per block and per stage, before and
after.

**Other stored state:** a pending `after` run whose payload no longer
decodes refuses the start (drain under the old release first, as today);
request-key records are kept unchanged (they are answers already given);
driver claims and leases are concept rows and are mapped like any other.

## After the review (2026-12-10)

- **Exact history matches first.** A store whose schema matches no history
  file exactly, and could extend several, is refused when those starting
  points would run different steps; a silent additive match must never skip
  a step.
- **Journals support migrations explicitly;** nothing has a default that
  quietly skips the rollback copy. A rollback copy left by an earlier try is
  reused only after checking its store id, source schema, and sequence.
- **Steps are pure by the author's promise:** documented, and a test runs
  every registered step twice and compares the results.
- **One start path** takes the migration options; apps don't gain new
  generated entry points, and the schema history is written with one line
  per field.
- Not taken: validating intermediate values in a chain that skips a
  release. The intermediate state exists only in memory, and whatever
  survives the chain is checked against the current types.

## Moving rows into a parameter's set (decided 2026-12-10)

The first case beyond row-by-row mapping: the forum's Tagging and Linking
move from `a seq of TagLists with a unique Target, ...` to `a set of Targets
with ...` (fields on the parameter's set, see the SSF introduction, section
6). A step moves each row of an owned set into a parameter's set, keyed by
one of the old row's fields:

```rust
m.move_rows("Tagging.TagLists", "Tagging.Targets", "target", |old, new| {
    new.copy(old, ["applied"])
})
```

The old rows' own identities are dropped with the old set, so the move is
refused if any stored field anywhere can refer to them, and two old rows
with the same key are an error. The new rows' identities are the other
concept's, so nothing is allocated and no counter moves.

## Filling another concept's parameter set (added 2026-12-10)

Moving email from the forum's Authenticating to Profiling needed a second
operation: `m.backfill_parameter("Authenticating.Users", "Profiling.Users",
|old, new| ...)` adds a row to a parameter's set for every member of an owned
set that has none, mapping fields from the owned row (a profile for each
account that lacked one, its email copied, the username as display name). The
existing parameter rows are kept; nothing is allocated.

## A set that becomes a seq (added 2026-12-10)

`m.order_by_identity("Posting.Posts")` turns an owned set into a seq with the
same row, ordering the existing members by identity, once: identities carry no
order, but old data has nothing else to go by, and from then on the order is
state. Changing a set to a seq without this step is refused. The forum's
schema 0007 uses it for the sets whose queries promised an order
([task](tasks/forum-order.md)).

## Not now

Splitting or merging sets, reassigning an identity origin, and renumbering
are refused in the first version. When a case needs them: rows moving to a
new set get fresh identities and every reference is rewritten (the promise
check catches misses); a merged set keeps both origins as aliases. A
migration never reuses an identity or lowers a counter.

## Not chosen

- **Generated Rust types for old schemas** (Astra): typed migration code,
  but generated code for every old schema stays in the build forever.
- **A migration written in the composition language:** a second surface,
  and reactions must not run during a migration.
- **A declarative vocabulary** (drop, default, map into a stage): grows
  syntax exactly where migrations get interesting.
