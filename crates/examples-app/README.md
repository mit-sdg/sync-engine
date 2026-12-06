# examples-app

A test fixture, not a runnable application. Its build script generates Rust interfaces for the eleven example concepts in [`concepts/examples/`](../../concepts/examples/) and compiles them alongside hand-written value types. It also compiles the fixture concepts under [`concepts/`](concepts/), including a containment example with a deliberate specification warning. Its tests run the principles of `Publishing`, `Flagging`, and `Sessioning` as plain Rust actions in real flows.

## Status

Early test fixture in an unpublished workspace; it changes with the other crates. Today its actions are hand-written Rust functions against the generated state interface. Once [`codegen`](../codegen/README.md) generates action traits and query signatures, this crate will exercise those too.

## Example

The build script generates one Rust file per concept into `OUT_DIR`:

```rust
// build.rs
codegen::build(&manifest.join("../../concepts/examples"), &out)?;
```

Each concept owns its value types. `src/publishing/mod.rs` declares the hand-written `src/publishing/values.rs` (which supplies `Time`) next to the included generated file:

```rust
// src/publishing/mod.rs
pub mod values;                                         // hand-written value types
include!(concat!(env!("OUT_DIR"), "/publishing.rs"));  // generated
```

Tests write actions against the generated `Tx` facade and run them inside a flow on `engine::Store`. Run startup first to install the initial state:

```rust
fn publish(tx: &mut publishing::Tx<'_>, item: publishing::Item) {
    let published_at = tx.now();
    tx.items()
        .set_status(item, publishing::ItemStatus::Published { published_at });
}

let mut store = Store::new()?;
let mut state = publishing::State::new(&mut store)?;
let origin = engine::Origin::new(&mut store)?;
let item = store.startup(0, 0, |flow| {
    let item = publishing::Item::bind(origin.allocate(flow)?);
    state.tx(flow)?.items().set(item, publishing::ItemFields {
        status: publishing::ItemStatus::Draft,
    });
    Ok::<_, Fault>(item)
})?;
store.flow(42, 0, |flow| {               // the flow's time and random seed
    let mut tx = state.tx(flow)?;
    publish(&mut tx, item);
    Ok::<_, Fault>(())
})?;
```

## How it fits

`examples-app` exercises the full workspace pipeline end to end: [`spec`](../spec/README.md) reads the specifications in [`concepts/examples/`](../../concepts/examples/), [`codegen`](../codegen/README.md) generates the Rust modules at build time, and [`engine`](../engine/README.md) runs the flows in tests.

## Developing

```sh
cargo test -p examples-app  # compile all eleven examples and run flow tests
cargo clippy --all-targets
cargo fmt
```

## Design notes

- [`concepts/examples/`](../../concepts/examples/): the eleven example specifications compiled here.
- [`notes/engine/04-codegen.md`](../../notes/engine/04-codegen.md): how generated concept modules are structured.
- [`notes/engine/05-store.md`](../../notes/engine/05-store.md): how flows execute against the store.
