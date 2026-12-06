# codegen

`codegen` turns a checked SSF schema into Rust types. It does not generate
storage, transactions, or action implementations yet.

From the workspace root, print an example module:

```sh
cargo run -p codegen -- concepts/examples/Publishing.concept
```

The module includes a fieldless `Status` enum and an `ItemStatus` enum whose
`Published` variant requires a publication time. `ItemFields` uses
`ItemStatus`; `ItemStatus::kind()` returns the fieldless `Status`.

A build script calls `codegen::build(concepts_dir, out_dir)` to read the
concepts and write one Rust file per concept. Include each file inside its
concept module beside that module's hand-written `values` module. See
[`examples-app`](../examples-app/) for the layout.

`cargo test -p codegen` checks diagnostics and the printed example modules.
After a deliberate change, refresh the snapshots with
`UPDATE_EXPECTED=1 cargo test -p codegen --test snapshots` and review the diff.

Design: [Generating Rust from a concept](../../notes/engine/04-codegen.md).
