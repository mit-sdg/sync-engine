# Generating Rust from a concept

Roadmap decisions 6 and 9. **Decided with the lead designer on 2026-12-06**
except where marked *proposed*.

## The idea

The `.concept` file is the source of truth. At build time, the engine reads
it and generates the Rust interface the concept's implementation must use. If
the implementation disagrees with the specification, the build fails: the two
cannot drift apart.

## Decided

| Question | Decision |
| --- | --- |
| Mechanism | **A build script.** The app's `build.rs` calls `concept::read` on every `concepts/**/*.concept`, and writes one Rust file into the build output, which the app includes. Specification errors fail the build with the reader's messages (`Publishing.concept:12:5: …`). Rebuilds when a `.concept` file changes. A command prints the generated module for any concept, so it can be read. |
| The generator | A small `codegen` crate: schema in, Rust text out. No input or output of its own; the build script does the files. Tested by snapshots of the generated Rust for the example concepts. The same generator could serve a procedural macro or committed files later. |
| Saved schema (decision 9) | **None.** The build script reads the `.concept` files directly. |
| Stage fields | **Enum variants that carry their fields:** `Status::Published { published_at: Time }`. A member cannot be in a stage without that stage's fields, and loses them on leaving: a missing field is a compile error. A classification declared inside a stage becomes a field of that variant (a nested enum). |
| Where concepts live | **One app crate, one module per concept.** Each concept's code gets a transaction on its own state only (`Tx<publishing::State>`), so the type system keeps concepts independent. |
| Actions | Milestone 1: plain Rust functions written against the generated state interface. Once the action syntax is designed, the `actions` section also generates a trait; the implementation's `impl publishing::Actions for Publishing` must then match it exactly (missing, extra, or mistyped actions are compile errors). |

## Decided after advisor review (Astra, `../advisors/12-codegen/`)

- **Value types are per concept**, as SSF already says (one name is one type
  within a concept; values crossing concepts are matched by representation).
  The build script writes one file per concept; the app's module for a
  concept holds `pub mod values;` (its value types, written by hand) and
  includes its generated file, which refers to `values::Title`.
- **One identity representation.** Owned identities and parameters both wrap
  `engine::Ref`, because an action may receive an identity from another
  instance of the same concept: `PostId(engine::Ref)`, `Author(engine::Ref)`.
  `Ref` is private to the engine (planned: an origin namespace and a number,
  16 bytes). Compositions convert identities at a binding, never through a
  blanket conversion, since two instances of one concept share Rust types.
- **Classifications: a value enum and a stage enum.** One fieldless enum per
  classification type (`Status { Draft, Published, Archived }`) for values,
  signatures, and keys; for the block that defines the stages, an
  owner-specific enum with stage fields
  (`PostStatus { Draft, Published { published_at }, Archived }`) with
  `kind() -> Status`. Two sets sharing `Status` do not share stage fields, and
  a client choosing `"published"` has not supplied a time. The schema must
  record which field defines a set's stages (two fields can share a type);
  added to the spec crate's next task.
- **Parameter data is named apart from the identity:** `User` is the
  identity, `UserFields` its data.

## Proposed: parameters

`concept Publishing [Author]`: `Author` is an identity that comes from outside
the concept. Generated as **a newtype over one engine-wide opaque reference**:

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Author(engine::Ref);
```

- Zero cost at run time (a newtype).
- Concept code cannot make one up or look inside it; only compositions convert
  between one concept's identity and another concept's parameter (for
  example a Posting `PostId` becoming a Publishing `Author`). How they do that
  belongs to the composition design.
- The alternative, Rust generics (`Publishing<A>`), would spread a type
  parameter through every signature and every generated type.

## What each SSF form becomes (*proposed*, the shape to review)

Using:

```text
concept Publishing [Author]

state
  a set of Posts with
    an Author
    a unique Slug
    a Title
    a Status is Draft, Published, or Archived

  a set of Published Posts with
    a publishedAt Time

  a Settings with
    a maxTitleLength Count
```

| SSF | Generated Rust |
| --- | --- |
| a set the concept owns (`a set of Posts`) | `PostId` (opaque, allocated by the engine, never reused); a row struct `Post`; `tx.posts()` with `add(Post) -> PostId`, `get`, one setter per field, `remove`, unordered iteration |
| a parameter (`[Author]`) | `Author(engine::Ref)`; a parameter's set with fields (`a set of Users with` beside `[User]`) is keyed by the outside identity: `tx.users().set(user, User { … })` |
| a top-level `seq` | the same, plus order: `append`, `move_before`, `remove`, ordered iteration |
| a singleton (`a Settings with`) | a struct `Settings`; `tx.settings().get() -> &Settings` and `set`; an optional singleton returns `Option` and has `clear`; `try_get()` during startup only |
| a singleton subset (`an optional Featured Item`) | `tx.featured_item().get() -> Option<ItemId>`, `set(item, fields)`, `clear` |
| a plain subset (`a set of Flagged Notes with`) | membership with its fields: `tx.flagged_notes().add(note, FlaggedNote { … })`, `remove`, `contains`, `get` |
| a classification | an enum, its stage fields in its variants; a stage is a subset you can iterate: `tx.posts().published()` |
| a value type (`a Title`) | used as `crate::values::Title`; the implementation must define every value type the concept uses (a missing one is a compile error) |
| `optional` | `Option<…>` |
| a field holding a member (`an Author`, `a Resolved Note`) | that identity type (`Author`, `NoteId`); subset membership is checked at commit |
| a set field (`a set of Tags`) | a set of elements per owner; with `with`, a map from element to its pair fields: `tx.recipe_ingredients(bread).set(flour, Ingredient { … })` |
| a seq field | an ordered list per owner |
| `unique` | a lookup per unique key, scoped: `find_by_slug(&Slug) -> Option<PostId>`, `find_published_by_…` for a stage |
| containment | no API: checked at commit |
| `Rule:` lines | doc comments on the generated module |

## Depends on decision 8 (storage and transactions)

The accessor methods above assume rows live in memory as structs, so
`get(id) -> Option<&Post>` can borrow. That and the transaction model (one
writer at a time, or parallel flows with snapshots and optimistic
concurrency) affect performance and later design, so they are decided with
the lead designer as decision 8. The type-level part of the generated code
(identities, enums, row structs, value-type imports, the build script) does
not depend on it and can be built first.
