# codegen-tests

`codegen-tests` is a test fixture, not a runnable application. Its build script generates Rust interfaces for the eleven example concepts in [`fixtures/concepts/examples/`](../../fixtures/concepts/examples/) and compiles them alongside hand-written value types. It also compiles the fixture concepts under [`concepts/`](concepts/), including a containment example with a deliberate specification warning. Its tests run the principles of `Publishing`, `Flagging`, and `Sessioning` through the generated action and query traits in real flows.

## Status

Early test fixture in an unpublished workspace; it changes with the other crates. Publishing, Flagging, and Sessioning implement both generated traits. Reviewing implements `Queries`; the remaining seven concepts compile their interfaces without implementing them. Sessioning draws token bytes from the store's entropy source. The principle test injects fixed byte blocks instead of OS randomness.

## Example

The build script generates one Rust file per concept into `OUT_DIR`:

```rust
// build.rs
codegen::build(&manifest.join("../../fixtures/concepts/examples"), &out)?;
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
use codegen_tests::publishing::{Publishing, Actions, Queries};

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
Reviewing uses `reviews.by_item(item)` for both the list of reviews and the
average rating without scanning other items' reviews.

## How it fits

At build time, [`codegen`](../codegen/README.md) reads the specifications
through [`concept`](../concept/README.md) and generates the Rust modules.
The tests run flows with [`engine`](../engine/README.md).

## Developing

```sh
cargo test -p codegen-tests  # compile all eleven examples and run flow tests
cargo run --release -p codegen-tests --example store
cargo clippy --all-targets
cargo fmt
```

The store benchmark times appending and committing 50,000 reviews, running
2,000 item lookups (100,000 matches total), and running 10,000 flows that read
and edit a review.

## Design notes

- [`fixtures/concepts/examples/`](../../fixtures/concepts/examples/): the eleven example specifications compiled here.
- [`notes/engine/04-codegen.md`](../../notes/engine/04-codegen.md): how generated concept modules are structured.
- [`notes/engine/05-store.md`](../../notes/engine/05-store.md): how flows execute against the store.
