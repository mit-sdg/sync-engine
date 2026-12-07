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

Value types must be plain data: nothing can change through a shared reference (no `Cell`, `RefCell`, or shared mutable pointers), and `Eq` and `Hash` must agree.

When a flow commits, the store checks the five promises of the state:

1. Every member a field mentions is in its set.
2. Required fields are present.
3. A subset-typed field holds a subset member.
4. Containment holds.
5. Uniqueness holds.

## Status

Early, unpublished, and still changing.

- **Today:** in-memory store, opaque identities, single-writer transactional flows with an undo log, deterministic time and randomness supplied by each flow, and commit-time checks for all five promises.
- **Planned:** flows running in parallel (actions are already deterministic and replayable because time and randomness come from the flow), persistence, and a wire encoding for identities.

## Example

Install each concept's generated `State` in a `Store`. Pass required
singleton rows to `State::new` through the generated `Initial` struct;
rows with only optional or collection fields start empty. Use
`store.startup(now, seed, …)` if the app needs a flow to seed members.
In a `store.flow(now, seed, …)` callback, actions use `state.tx(flow)` and
queries use `state.read_tx(flow)`. Both check that the state belongs to
the flow's store.

For example, a Publishing query can read the public items:

```rust
use examples_app::publishing::{Publishing, Queries};

let published = store.flow(42, 0, |flow| {
    let read = state.read_tx(flow)?;
    Ok::<_, engine::Fault>(Publishing.published(&read))
})?;
```

`ReadTx` borrows the flow immutably and sees changes already made by that
flow. Required singletons return their row view through both `Tx` and
`ReadTx`. A required singleton subset reads as `None` when unset, but
must be set by commit. A unique lookup with more than one match returns
`None` on `ReadTx`; on writable `Tx` it records a fault.

Concept code cannot construct or record a `Fault`. The store reports
engine faults separately from declared refusals.

When an action flow returns `Ok`, the store checks the state's promises.
A refusal, fault, or broken promise restores the previous state. See
[the principle tests](../examples-app/src/principles.rs) for setup and examples.

## How it fits

`engine` is the runtime end of the pipeline: [`spec`](../spec/README.md) reads `.concept` files, [`codegen`](../codegen/README.md) generates the Rust interfaces, and those generated modules run on `engine`. [`examples-app`](../examples-app/README.md) runs real flows against generated interfaces.

## Developing

```sh
cargo test -p engine        # transaction and promise tests
cargo test -p examples-app  # actions against generated interfaces
cargo clippy --all-targets
cargo fmt
```

## Design notes

- [`notes/engine/05-store.md`](../../notes/engine/05-store.md): store, identities, flows, and commit checks.
- [`notes/engine/04-codegen.md`](../../notes/engine/04-codegen.md): the generated interface `engine` supports.
