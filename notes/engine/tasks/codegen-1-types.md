# Task: code generation, step 1 (the types)

Read `notes/engine/04-codegen.md` first, then `AGENTS.md`, then the schema
types in `crates/spec/src/schema.rs` and the SSF notes it points to
(`notes/ssf/05-classifications.md`, `06-singletons.md`, `08-identities.md`,
`10-set-field-fields.md`).

Work in the worktree given in the message that sent you here, on its branch.
Another worker is reorganizing `crates/spec/src` at the same time: do not
change anything under `crates/spec/`. Use only the `spec` crate's public API
(`spec::read`, `spec::Reading`, `spec::schema::*`, `spec::Diagnostic`).

## Scope

The **type-level** part of the generated Rust only: everything that does not
depend on how state is stored or how transactions work (decision 8, not yet
decided). No `Tx`, no accessors, no store.

## What to build

1. **`crates/engine`** (a placeholder for the runtime): only the two opaque
   identity types the generated code needs, `engine::Id` (an identity the
   concept allocates) and `engine::Ref` (an identity from outside, held
   through a parameter). Make them small `Copy` types with private
   contents and a short doc comment saying their representation is decided
   with storage. Nothing else.
2. **`crates/codegen`**: `pub fn generate(schema: &spec::schema::Schema) -> String`
   (one concept's module), plus a build-script helper
   `pub fn build(concepts_dir: &Path, out_file: &Path) -> Result<(), String>`
   that reads every `*.concept` under the directory with `spec::read`, fails
   with the reader's diagnostics (as `file:line:column: message`) if any file
   has an error, prints warnings with `cargo:warning=`, emits
   `cargo:rerun-if-changed` for the directory and each file, and writes one
   file with one `pub mod <concept_in_snake_case> { … }` per concept.
   No input or output in `generate`; keep it plain string building (no
   template engine, no new dependencies unless you can justify one in
   `Cargo.toml` with a comment).
3. **What `generate` emits** for a concept, following the mapping table in
   `04-codegen.md`:
   - an identity newtype per owned top-level set (`PostId(engine::Id)`) and
     per parameter (`Author(engine::Ref)`), with
     `Clone, Copy, Debug, PartialEq, Eq, Hash`;
   - a row struct per top-level set and per singleton, one `pub` field per
     schema field (snake_case names), types as in the table (`Option` for
     `optional`; identity types for members and subset members; value types
     as `crate::values::Title`);
   - a struct per declared subset that has fields (`FlaggedNote`), and per
     set field with a `with` block (`RecipeIngredient`, or a name derived as
     owner member + element member);
   - an enum per classification type, its variants carrying the stage's
     fields (`Published { published_at: crate::values::Time }`); a
     classification declared inside a stage becomes a field of that variant;
     a classification used outside a set (on a singleton or a set field's
     pair) is a plain enum without stage fields;
   - collections: `BTreeSet<…>` for a set field of identities without `with`
     is fine for now (say in a comment that storage may change it), `Vec<…>`
     for a seq field, `BTreeMap<element, pair struct>` for a set field with
     `with`;
   - `Rule:` lines as doc comments on the module, and the concept's purpose
     as the module's first doc line.
   Every name must be a valid Rust identifier from SSF names in any cased
   script (Rust allows Unicode identifiers); escape Rust keywords
   (`r#type`).
4. **`crates/examples-app`**: a small app crate whose `build.rs` calls
   `codegen::build` on the repository's `concepts/examples/` directory, with a
   `values` module defining every value type the eleven examples use (as
   simple newtypes; this is only a fixture), so the generated code
   **compiles**. A test in it constructs a few generated types (a `Post` with
   a `Status::Published { .. }`), to show they are usable.
5. **A print command**: `cargo run -p codegen -- <file.concept>` prints the
   generated module, or the reader's diagnostics.

## Tests

- Snapshot tests in `crates/codegen/tests/` of the generated Rust for every
  example concept (`.rs.expected` next to each, refreshed with
  `UPDATE_EXPECTED=1` like the spec crate's message snapshots).
- The examples app compiling is itself a test of the generated code.
- A test that a concept with an error fails `build` with the reader's
  message.

## Rules of the road

Follow `AGENTS.md` (plain synchronous Rust, no `unwrap`/`expect`/`panic`
outside tests, deterministic output in declaration order, one job per
module). Use `~/.cargo/bin/cargo`. Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, and
`fmt --check` pass with no warnings.

## Report back

Files added, line counts per crate, a sample of the generated Rust for one
example (Publishing or Grading-style concept with a classification and stage
fields), and any mapping question you had to decide yourself.
