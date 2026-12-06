# codegen

`codegen` turns a checked SSF schema into Rust types and typed accessors for
the in-memory store. Actions are still hand-written Rust functions.

From the workspace root, print an example module:

```sh
cargo run -p codegen -- concepts/examples/Publishing.concept
```

The module includes a fieldless `Status` enum and an `ItemStatus` enum whose
`Published` variant requires a publication time. `ItemFields` uses
`ItemStatus`; `ItemStatus::kind()` returns the fieldless `Status`.

A build script calls `codegen::build(concepts_dir, out_dir)` to read the
concepts and write one Rust file per concept. File stems must match concept
names. Use a separate output directory per input tree: the build helper tracks
its outputs there and removes stale ones. Include each generated file inside
its concept module beside the hand-written `values` module. See
[`examples-app`](../examples-app/) for the layout.

`cargo test -p codegen` checks diagnostics and the printed example modules.
After a deliberate change, refresh the snapshots with
`UPDATE_EXPECTED=1 cargo test -p codegen --test snapshots` and review the diff.

Design: [Generating Rust from a concept](../../notes/engine/04-codegen.md).
