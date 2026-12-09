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

- From `state`: identities, row structs, classification and stage enums, and typed state access. `Tx` can write; `ReadTx` exposes only reads.
- From `actions` and `queries`: traits, refusal enums, and structs for results with several parts. A missing or mistyped method or an undeclared refusal is a compile error.

## Example

Print the exact Rust file the build helper writes for [`Publishing.concept`](../../fixtures/concepts/examples/Publishing.concept):

```sh
cargo run -p codegen -- fixtures/concepts/examples/Publishing.concept
```

Both entry points use the workspace's pinned `rustfmt` when installed. The output is an includable file, not a standalone module; its header notes the handwritten `values` module when one is needed.

The top-level set field `a Status that is Draft, Published, or Archived` generates a fieldless `Status` enum and an `ItemStatus` enum whose `Published` variant requires a `published_at` value; `ItemFields` uses `ItemStatus`, and `ItemStatus::kind()` returns the fieldless `Status`. Because `ItemStatus::Published` cannot be constructed without `published_at`, a published item without a publication time is a compile error, and moving an item to `Archived` drops the field.

In an application, call `codegen::build` from `build.rs` and include the generated file inside each concept's module next to its hand-written `values` module (which defines value types such as `Time`):

```rust
// build.rs
codegen::build(&manifest.join("../../fixtures/concepts/examples"), &out)?;
```

```rust
// src/publishing/mod.rs
pub mod values;                                         // hand-written value types
include!(concat!(env!("OUT_DIR"), "/publishing.rs"));  // generated
```

Implement the generated `Actions` and `Queries` traits on your concept's Rust type. For Publishing, `publish` takes an item and a writable transaction and returns either `values::Time` or `PublishRefusal`. The `published` query takes a read-only transaction and returns `Vec<PublishedRow>`. Define any value types used only in signatures in the same `values` module.

Compositions and tests bind an outside `engine::Ref` with the generated parameter type's `bind` method. Owned-set `add` and `reserve` (and owned-seq `append`) return the new identity directly. A seq field's `append` returns `()`; a failed projection faults the flow. Concept actions receive typed identities. The dispatcher can convert one to an opaque `engine::Ref` with `From`. Engine faults are reported by the flow, not by concept code.

Table handles on both `Tx` and `ReadTx` have read-only `by_<field>` lookups
for fields that hold identities. For example, `read.reviews().by_item(item)`
yields `ReviewId`s. A collection matches each row once if any element holds
the identity. Stage and nested pair paths qualify the name (for example,
`by_direct_person` for the `person` field of a Direct Share). Lookups yield
matches in identity order, even on a seq. Generated names are disambiguated
if they would clash with an existing method.

If a required singleton has a required scalar field, pass its row in the generated `Initial` struct: `State::new(store, Initial { limits })`. Required singletons with only optional or collection fields start empty. If none need a row, use `State::new(store)`. Both `Tx` and `ReadTx` return the row view directly for a required singleton, or an `Option` for a singleton subset. A required subset must be set by commit.

Generated identities, classifications, stages, and rows implement
`engine::wire::Wire`. Use `State::wire_origins()` to find the owned sets'
and seqs' allocating origins for wire registration. Handwritten value
types implement `Wire`, describe their wire shape, and decode to their
normalized form. An app implements `engine::Served` so a transport can find
and run requests without using the generated app's types. Its registry
describes each request's inputs, answer, error codes, and whether it may
write. Generated read-only requests and views take shared access to the app.
An application and its stored value types must be safe to send and share
between threads.

Value types must be plain data: nothing can change through a shared reference (no `Cell`, `RefCell`, or shared mutable pointers), and `Eq` and `Hash` must agree.

For example, a `Tag(Cell<u32>)` with a hash of the inner number could change a stored tag through its read view, bypassing both rollback and the unique index. This representation is outside the value-type contract.

Use a separate output directory per input tree: `codegen::build` tracks its outputs there and removes stale files. See [`examples`](../examples/README.md) for a working layout.

## How it fits

`codegen` uses [`concept`](../concept/README.md) to read and check `.concept`
files and generates Rust modules that run on [`engine`](../engine/README.md).
[`examples`](../examples/README.md) runs `codegen::build` on all eleven example
concepts and compiles the output.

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
- [`notes/spec/02-actions-and-queries.md`](../../notes/spec/02-actions-and-queries.md): signatures, refusal codes, and generated Rust.
- [`notes/ssf/`](../../notes/ssf/): what SSF means.
