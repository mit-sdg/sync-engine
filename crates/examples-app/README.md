# examples-app

A test fixture, not a runnable application. Its build script generates Rust interfaces for the eleven example concepts in [`concepts/examples/`](../../concepts/examples/) and compiles them alongside hand-written value types. It also compiles the fixture concepts under [`concepts/`](concepts/), including a containment example with a deliberate specification warning. Its tests run the principles of `Publishing`, `Flagging`, and `Sessioning` through the generated action and query traits in real flows.

## Status

Early test fixture in an unpublished workspace; it changes with the other crates. Three concepts implement the generated `Actions` and `Queries` traits. The other eight compile their interfaces without implementing them. Sessioning's tokens come from flow randomness and are not production credentials. The principle test supplies distinct seeds to flows that issue tokens.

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

After seeding an item and a successful `draft`, a test can publish it at
the flow's time and read back the resulting row:

```rust
use examples_app::publishing::{Publishing, Actions, Queries};

let published_at = store
    .flow(42, 0, |flow| Publishing.publish(&mut state.tx(flow).unwrap(), item))
    .unwrap();
let rows = store
    .flow(43, 0, |flow| {
        let read = state.read_tx(flow)?;
        Ok::<_, engine::Fault>(Publishing.published(&read))
    })
    .unwrap();

assert_eq!(rows[0].published_at, published_at);
```

Sessioning supplies its limits at state creation with `sessioning::Initial`.
Flagging returns no details for a missing flag and refuses to decide a flag
that is not open. Sessioning refuses refresh for unknown or expired tokens.
See [the principle tests](src/principles.rs) for setup and refusal checks.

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
