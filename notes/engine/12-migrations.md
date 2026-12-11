# Declared migrations

A declared migration transforms stored rows when the additive compatibility
rule cannot preserve their meaning. The app supplies Rust steps and
generated schema descriptions to its normal start path. Migration runs
before startup flows, drivers, and requests. [Persistence](08-persistence.md)

## Declaring a step

Keep the generated stored schema descriptions in release order. The
Tasks app registers `schema/0001.json` and `schema/0002.json` as
`SchemaVersion` values. Its `tasks-serve schema <file>`
command writes the description for the build. The history check compares
the newest description with the app's schema and requires a Rust
`Step` for each adjacent change the additive rule refuses.

A `Step` names its `from` and `to` schema versions and supplies a function.
The Tasks step orders tasks by identity and hashes stored session tokens.
It maps session rows by field name.

```rust
fn order_tasks_and_hash_sessions(m: &mut Migration<'_>) -> Result<()> {
    m.order_by_identity("Tasking.Tasks")?;
    m.rows("Sessioning.Sessions", |old, new| {
        let token = old
            .get("token")
            .ok_or_else(|| LoadError::Migration("Missing token".into()))?;
        let Value::String(token) = &*token else {
            return Err(LoadError::Migration("Expected token text".into()));
        };
        new.copy(old, ["user", "expiresAt"])?;
        new.set("tokenHash", TokenHash::of(token).encode(&WireCx::default()))?;
        old.drop("token")
    })
}
```

A mapped row uses name-keyed wire values. The migration checks the source
row against the stored description and the mapped row against the step's
destination description. A present old field needs to be transferred or
marked with `old.drop("…")`. Reading a field with `get` alone leaves it
unaccounted for. An error in a mapping names the block and identity, with
field details where available. Full decoding with the app's Rust value
types and the app's promise check run on the result of the chain.

`rows` preserves identities, counters, membership, and order. The engine
carries forward unchanged and additive blocks. A changed block needs an
applicable mapping. The author makes the step pure using the supplied
rows and `m.now()`, the last committed time. The Tasks tests reopen a
fixture journal and check the migrated rows, task order, and identity
counters. [Migration test](../../example-apps/tasks/tests/file_server/migrations.rs)

## Moving rows into a parameter's set

`move_rows(source, destination, key, map)` moves an owned set or seq
into a parameter's set with fields. The source declaration leaves the
schema. A field in each old row supplies the destination identity. The
destination must be unused apart from implied members, and the move must
supply every implied member. Duplicate keys and stored schema references
to the old identities cause an error.

## Other row operations

| Operation | Effect |
| --- | --- |
| `backfill_parameter(source, destination, map)` | For each member of an owned set or seq missing from an unchanged parameter's set, adds a row with that member's identity. Existing parameter rows are kept. The source must be an identity origin of the destination. |
| `order_by_identity(block)` | Converts an owned set into a seq with the same row. It initializes order by numeric identity, giving a deterministic order for existing members. Later changes to that order are stored as seq edits. |

These operations allocate no identities. Splitting or merging owned sets
and renumbering members have no migration operation. The identity origin
of an existing declaration cannot be reassigned.

## Choosing and applying steps

Startup replays the journal under its stored schema. It prefers an exact
match in the registered history. For an inexact match, it looks for
descriptions compatible in either additive direction. The app refuses
when the candidates imply different steps or when a direct additive
upgrade conflicts with a matching migration path. With no applicable
step, startup uses the additive rule or refuses the upgrade.

The engine applies the chain in memory. Mapped rows are checked against
each step's schema. Pending `after` runs must keep compatible payload
descriptions throughout and decode in the final app. Request-key
records and failed `after` runs remain stored history. Driver claims
and leases are concept rows and follow the same rules as other rows.

## Publishing and verifying

A journal used with migration options must implement the migration
interface. The file journal finishes recovery and saves an independent
rollback copy under `before-migration-<sequence>`. It reuses an existing
copy only after checking its store id, source schema, and source sequence.

The app publishes the checked result as one synced transition checkpoint
in a new log segment, then runs startup. A crash during publication leaves
either the source state or the published migrated state. The published
schema already matches the app, so restart skips the migration. For
rollback, stop the upgraded app and open the saved copy with the binary
that accepts the source schema. Its state ends at the sequence before
migration.

The Tasks command `tasks-serve verify --migrate <directory>` replays and
checks the upgrade without publishing it or running startup. It prints
before and after row counts by block and stage. Use a stopped store or a
copy. The command takes a shared lock when the lock file exists.

## Not chosen

- Generated Rust types for old schemas keep code for every supported
  source schema in the build.
