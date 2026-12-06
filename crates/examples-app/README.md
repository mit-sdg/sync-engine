# examples-app

This build fixture compiles the Rust types generated for the eleven
[example concepts](../../concepts/examples/). It is not a runnable app.

From the workspace root, run:

```sh
cargo test -p examples-app
```

The tests construct generated rows, including one with publication fields
required by its stage. Each concept owns its value types. For example,
[`publishing/mod.rs`](src/publishing/mod.rs) includes the generated items
and declares the hand-written [`publishing::values`](src/publishing/values.rs)
module that supplies `Time`.

See [`codegen`](../codegen/) to print a generated module or use the build
helper in another crate.
