# Generating Rust from a concept

The `.concept` file specifies the Rust interface a concept implements.
The generator emits types and traits from the checked schema, so Rust checks
that the implementation has the specified action and query signatures. The
behavior prose describes what the implementation must do.

## Build inputs and outputs

An application's `build.rs` calls `codegen::build` for a tree of concepts or
`codegen::build_app` to include the application and its compositions.
The build helpers track the input paths for Cargo, read the concept files
directly, and write one Rust file per concept into the build output.
`build_app` also writes `app.rs`. There is no intermediate schema file.

The reader's errors fail the build with file, line, and column. Warnings
are reported separately. The filename stem must match the concept name, and
generated module filenames must be distinct. The application includes each
file in its concept module. It defines its handwritten value types in that
module's `values` module.

`codegen::generate` takes a checked concept schema and returns Rust text.
The build helpers handle files and format the generated Rust when the
workspace toolchain's `rustfmt` is available.
`cargo run -p codegen -- <file.concept>` prints the includable concept module.

## State and identities

An owned set gets a generated identity type such as `PostId`. A parameter
gets its own type, such as `Author`. Both wrap an opaque `engine::Ref`.
Composition bindings convert identities between these types at the
application boundary. A parameter set with fields gets a row type named
apart from its identity, such as `UserFields` and `User`.

Each concept has generated `State`, `Tx`, and `ReadTx` types. Actions
receive mutable access to their concept's state. Queries receive shared read
access. Reads of rows with fields return views with getters. Mutations go
through generated methods so the store can track the changes.

| State form | Generated interface |
| --- | --- |
| Owned set or seq | `add` for a set or `append` for a seq allocates a member. Both support `reserve` and `fill`. A seq adds ordered traversal and `move_before`. |
| Stored parameter set or seq | `set(identity, …)` uses an existing outside identity. A parameter seq also supports `move_before`. |
| Singleton | `get` returns a view for a singleton with fields. Optional singletons return an `Option` and have `clear`. A required singleton with a required scalar field takes its initial row through `Initial` at state creation. |
| Plain subset | `add` or `append` takes a base member identity and the subset fields, if any. The subset has its own membership access. |
| Singleton subset | `set` selects a base member, with subset fields when present. The optional form has `clear` and returns an `Option`. The required form has `is_set` and returns an identity from `get`. |
| Set or seq field | Access is scoped to its owner. A set field with a `with` block stores and exposes fields per owner–element pair. A seq field exposes positional edits. |
| `unique` | A lookup scoped to the set, subset, stage, or owner of the key, such as `find_by_slug`. |
| Identity field on a table | A reverse lookup, such as `posts.by_author(author)`. |
| `Rule:` | A comment in the generated file. |

A classification has a fieldless value enum such as `Status` for signatures
and keys. The field that defines stages gets a separate enum with the stage
fields on its variants, such as `PostStatus::Published { published_at }`.
This requires the fields when constructing a stage and keeps them with that
stage. `kind()` returns the fieldless value. Each stage has an iterator on
the set or seq accessor.

## Actions, queries, and encoding

The `Actions` and `Queries` traits use the checked inputs and outputs.
An action with refusal codes returns a `Result` whose error is the generated
refusal enum. An action without outputs returns `()` on success. A single
output part keeps its type. Multiple parts produce a struct. Query shape
wraps the result in `Option` or `Vec` for optional or many results.

The generated code includes wire and persistence support. Handwritten
value types implement `engine::wire::Wire`. The store also relies on those
types behaving as plain data. [The store and transactions](05-store.md)
explains the mutation and indexing rules.
