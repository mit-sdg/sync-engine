# composition

`composition` reads reactions, requests, views, computations, and constants from
`.composition` text. It returns owned syntax with source positions and diagnostics
in source order. It does not resolve names or check types against an app or
concept schema.

## Read a composition

In another workspace crate, add `composition = { path = "../composition" }`
under `[dependencies]`, then call the reader:

```rust
let reading = composition::read("constant staffCapabilities = [Grade, Moderate]\n");

assert!(reading.diagnostics.is_empty());
assert_eq!(reading.composition.declarations.len(), 1);
```

A declaration's position is 1-based and counts characters. On invalid input the
reader can return declarations it was able to read alongside its diagnostics.
The written model keeps names and literal spellings unresolved, and does no
file input or output.

The [composition language](../../notes/compositions/02-language.md) defines the
forms. The [crate map](../../notes/compositions/03-naming-and-crates.md) describes
where app and concept checking fit.

## Tests

Run `cargo test -p composition` from the workspace root. The tests read the
[Commons examples](../../compositions/commons/), the
[language examples](../../compositions/examples/), and
[invalid compositions](../../compositions/bad/). After a deliberate message
change, run `UPDATE_EXPECTED=1 cargo test -p composition --test messages` and
review the snapshot diff.
