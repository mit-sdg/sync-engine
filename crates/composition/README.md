# composition

`composition` reads reactions, requests, views, computations, and constants from
`.composition` text. It returns owned syntax with source positions and diagnostics
in source order. A separate check resolves those declarations against an app and
its concept schemas.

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

## Check an app's compositions

Read each file first and report any syntax errors. Pass the written models to
`composition::check` together, in file order, with the checked app and the same
concept schemas used to check it:

```rust,ignore
let checking = composition::check(&written_files, &app, &schemas);
for item in &checking.diagnostics {
    eprintln!("{}:{}", file_names[item.file], item.diagnostic);
}
if let Some(program) = checking.composition {
    // Request wire shapes, typed bodies, and resolved calls are in program.
}
```

Views, computations, and constants are visible across the files. Checking
returns no checked model on errors; warnings do not stop it. Trigger cycles
and the flow tree are not checked in this pass.

## Tests

Run `cargo test -p composition` from the workspace root. The tests read the
[Commons examples](../../compositions/commons/), the
[language examples](../../compositions/examples/), the checked
[Blog examples](../../compositions/examples/blog/), and
[invalid compositions](../../compositions/bad/). After a deliberate message
change, run `UPDATE_EXPECTED=1 cargo test -p composition --test messages` and
review the snapshot diff.
