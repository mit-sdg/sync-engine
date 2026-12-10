# engine

`engine` runs concepts. It keeps the state of every concept in memory, and
it runs **flows**.

A flow is one request worked through the application: an action, and
whatever follows from it. A flow runs as one transaction: it keeps all its
changes, or none of them.

The engine gives out opaque 16-byte identities that are never reused.
Owned-set `add` and `reserve` return an identity directly. On exhaustion,
they record a fault and return a never-issued identity: reads find no row
and writes fault. The flow cannot commit.

Flows run one writer at a time with an undo log. A flow can change several concepts and keeps all its changes or none: a refusal, a fault, or a broken promise leaves no trace and is returned as a value, never a panic. A running flow cannot be replaced by a flow from another store. Concept code reads through views and writes through generated accessors. Top-level seqs and seq fields store their order in memory as vectors.

Tables index rows by identity number, using 1,024-slot pages per origin.
A page is allocated for its first entry and freed after its last entry is
removed. Far-apart numbers can stay in sparse slots to avoid large
allocations. Removed and reserved slots are not readable as rows. Sets
iterate by origin and number; seqs keep their explicit order.

Value types must be plain data: nothing can change through a shared reference (no `Cell`, `RefCell`, or shared mutable pointers), and `Eq` and `Hash` must agree.

When a flow commits, the store checks the four promises of the state:

1. Every member a field mentions is in its set.
2. Required fields are present.
3. A subset-typed field holds a subset member.
4. Uniqueness holds.

## Status

Early, unpublished, and still changing.

- **Today:** in-memory state, single-writer flows, savepoints, commit-time promise checks, stable wire names, and an optional file-backed journal.
- **Read-only flows:** concurrent shared reads of committed state.

## Example

Install each concept's generated `State` in a `Store`. Pass required
singleton rows to `State::new` through the generated `Initial` struct;
rows with only optional or collection fields start empty. Use
`store.startup(now, seed, …)` if the app needs a flow to seed members.
In a `store.flow(now, seed, …)` callback, actions use `state.tx(flow)` and
queries use `state.read_tx(flow)`. Both check that the state belongs to
the flow's store.

Use `store.read(now, …)` to run a shared read. Its time is at least the
latest committed time known to the store. A read sees one committed state
and has its own fault record.

For example, a Publishing query can read the public items:

```rust
use codegen_tests::publishing::{Publishing, Queries};

let published = store.read(42, |flow| {
    let read = state.read_tx(flow)?;
    Ok::<_, engine::Fault>(Publishing.published(&read))
})?;
```

`ReadTx` borrows the flow immutably and sees changes already made by that
flow. Required singletons return their row view through both `Tx` and
`ReadTx`. A required singleton subset reads as `None` when unset, but
must be set by commit. A unique lookup with more than one match returns
`None` on `ReadTx`; on writable `Tx` it records a fault. Identity-field
lookups such as `read.reviews().by_item(item)` share the promise checks'
reverse index. They reflect uncommitted edits and roll back with the rows.

Debug builds shuffle set iteration, including stage membership and collection
field accessors. Write flows use the supplied seed. Shared reads use their
effective read time. A sequence keeps its stored order.

The store reports faults separately from declared refusals. A dispatcher
can use `Flow::savepoint` and `undo_to` to discard a refused call's writes
without clearing a fault or reusing identities. `Reply::from_flow` turns a
request's result into a reply after commit checks; the app supplies the
trace recorder. See the [composition tests](tests/compositions.rs).

Supply secure bytes with `Store::with_entropy` when an action needs to
mint a token. The engine does not obtain OS randomness itself.
`Tx::entropy` is separate from the seeded `Tx::random`; a failed draw
faults the flow. See [the principle tests](../codegen-tests/src/principles.rs)
for a fixed test source.

For wire decoding, register allocating origins in `WireCx` and bind the
allowed origins for each generated identity type with `set_kind`. Register
the original name first; later names are aliases. A wire identity looks like
`Posting.Posts~17`. Decoding checks the kind. Membership checks happen
during flows. See the [generated wire tests](../codegen-tests/src/wire_tests.rs).

## Journals

Pass an optional `Box<dyn engine::persistence::Journal>` as the last
argument to the generated `App::start`. The app restores the journal's
snapshot and changes, checks the promises over the whole store, and runs
startup. A writing flow answers after the journal confirms its commit.
A journal failure faults the flow and stops the app. Hosts can read the
fatal fault through `Served::stopped` and its typed cause through
`Fault::persistence_error`. The file-backed implementation is in
[`persistence`](../persistence/README.md).

Use `App::snapshot` to export committed state, `App::checkpoint` to save
a checkpoint to an installed journal, and `App::schema_description` to
describe the stored shape. Supply former names through the `aliases` field
of `StartOptions` when calling `App::start`. A value type that changes its
normalization must bump `Wire::NORMALIZATION_VERSION`.

## How it fits

The Rust modules from [`codegen`](../codegen/README.md) use `engine` types
for state access and transactions. [`examples`](../examples/README.md) runs
flows against those generated interfaces.

## Developing

```sh
cargo test -p engine    # transaction and promise tests
cargo test -p codegen-tests  # actions against generated interfaces
cargo run --release -p codegen-tests --example store  # store benchmark
cargo clippy --all-targets
cargo fmt
```

## Design notes

- [`notes/engine/05-store.md`](../../notes/engine/05-store.md): store, identities, flows, and commit checks.
- [`notes/engine/04-codegen.md`](../../notes/engine/04-codegen.md): the generated interface `engine` supports.
