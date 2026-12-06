# codegen

`codegen` generates Rust from a concept's specification (a `.concept` file;
see the [root README](../../README.md)). A concept's code is written in Rust
and must use the generated types, so the code cannot drift from the
specification. For example, if the specification says a published item has a
published time, the generated type for a published item cannot be built
without one.

`codegen` runs from an application's build script via `codegen::build(concepts_dir, out_dir)`. It reads each `.concept` file, checks that the file name matches the concept name, writes one Rust file per concept, removes files for concepts that no longer exist, and fails the build with the specification's own diagnostic messages if anything is invalid.

## Status

Early, unpublished, and still changing.

- **Today:** generates from the `state` section, identity types, row structs, a fieldless enum for each classification plus an enum whose variants carry each stage's fields, a `State`, and a typed `Tx` facade with read views, setters, lookups for unique keys, and access to subsets, pairs, and sequences.
- **Planned:** once the syntax of `actions` and `queries` is designed, `codegen` will also generate a trait from the `actions` section that the implementation must implement exactly (a missing, extra, or mistyped action becomes a compile error), along with query signatures.

## Example

Print the exact Rust file the build helper writes for [`Publishing.concept`](../../concepts/examples/Publishing.concept):

```sh
cargo run -p codegen -- concepts/examples/Publishing.concept
```

Both entry points use the workspace's pinned `rustfmt` when installed. The output is an includable file, not a standalone module; its header notes the handwritten `values` module when one is needed.

The generated file contains a fieldless `Status` enum and an `ItemStatus` enum whose `Published` variant requires a `published_at` value; `ItemFields` uses `ItemStatus`, and `ItemStatus::kind()` returns the fieldless `Status`. Because `ItemStatus::Published` cannot be constructed without `published_at`, a published item without a publication time is a compile error, and moving an item to `Archived` drops the field.

In an application, call `codegen::build` from `build.rs` and include the generated file inside each concept's module next to its hand-written `values` module (which defines value types such as `Time`):

```rust
// build.rs
codegen::build(&manifest.join("../../concepts/examples"), &out)?;
```

```rust
// src/publishing/mod.rs
pub mod values;                                         // hand-written value types
include!(concat!(env!("OUT_DIR"), "/publishing.rs"));  // generated
```

Compositions and tests bind an outside `engine::Ref` with the generated parameter type's `bind` method. Owned-set `add` and `reserve` (and owned-seq `append`) return `Result<Id, engine::Fault>`. A seq field's `append` returns `()`; a failed projection faults the flow. Concept actions receive typed identities; their underlying references are private.

Value types must be plain data: nothing can change through a shared reference (no `Cell`, `RefCell`, or shared mutable pointers), and `Eq` and `Hash` must agree.

For example, a `Tag(Cell<u32>)` with a hash of the inner number could change a stored tag through its read view, bypassing both rollback and the unique index. This representation is outside the value-type contract.

Use a separate output directory per input tree: `codegen::build` tracks its outputs there and removes stale files. See [`examples-app`](../examples-app/README.md) for a working layout.

## How it fits

`codegen` sits between [`spec`](../spec/README.md) and [`engine`](../engine/README.md): it parses and checks `.concept` files with `spec`, and emits Rust modules that run on `engine`. [`examples-app`](../examples-app/README.md) runs `codegen::build` on all eleven example concepts and compiles the output.

## Developing

```sh
rustup component add rustfmt --toolchain 1.100
cargo test -p codegen                                   # diagnostics and generated-code snapshots
UPDATE_EXPECTED=1 cargo test -p codegen --test snapshots # refresh snapshots after deliberate changes
cargo clippy --all-targets
cargo fmt
```

## Design notes

- [`notes/engine/04-codegen.md`](../../notes/engine/04-codegen.md): code generation design.
- [`notes/spec/01-concept-file.md`](../../notes/spec/01-concept-file.md): the `.concept` file format.
- [`notes/ssf/`](../../notes/ssf/): what SSF means.
