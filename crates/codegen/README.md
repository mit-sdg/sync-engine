# codegen

A *concept* is a part of an app with its own data and operations.
`codegen` turns a [`.concept` file](../../notes/spec/01-concept-file.md)
into Rust types for the data and traits for the operations. You
implement the traits. Rust checks the method signatures. When the
file says to refuse a call under certain conditions, your code
checks those conditions at run time.

## Publishing

[Publishing.concept](../../fixtures/concepts/examples/Publishing.concept)
lets authors draft, publish and archive items. The walkthrough below
explains the numbered lines, starting with the header and the data
in `state`.

```text
 1 | -- Publishing.concept
 2 |
 3 | concept Publishing [Item]
 4 |
 5 | purpose
 6 |   Let an item be prepared in private, made public, and later withdrawn.
 7 |
 8 | principle
 9 |   Ari drafts a post; nobody else can see it. She publishes it, and it becomes
10 |   visible, with the time it was published. Later she archives it: it is no
11 |   longer visible, and it no longer has a published time.
12 |
13 | state
14 |   a set of Items with
15 |     a Status that is
16 |       Draft, Published, or Archived
17 |
18 |   a set of Published Items with
19 |     a publishedAt Time
20 |
21 | actions
22 |   draft(Item)
23 |     the item becomes a draft
24 |     refuses AlreadyKnown when the item is already in the concept
25 |   resetDraft(Item)
26 |   publish(Item) : (publishedAt: Time)
27 |     the draft becomes published, and publishedAt is now
28 |     refuses NotADraft when the item is not a draft
29 |   archive(Item)
30 |     the published item becomes archived
31 |     refuses NotPublished when the item is not published
32 |
33 | queries
34 |   status(Item) : optional (Status)
35 |   published() : many (Item, publishedAt: Time)
```

The header on line 3 declares `Item` as a *parameter*. The app
supplies each item's identity. Publishing keeps a set of these items
and records a status for each one.

The `state` section uses [Simple State Form (SSF)](../../notes/ssf/).
For a field without an explicit name, the [concept reader](../concept/README.md)
lowercases the first letter of the type name. On line 15, `a Status`
gives the field `status`. SSF calls a field that lists its possible
values a *classification*.

Each value selects a subset of `Items` called a *stage*. Its name
combines the value and the set name. For example, `Published Items`
on line 18 contains every item whose `status` is `Published`. Line 19
gives this stage a field named `publishedAt` of type `Time`.

An *action* can change the data. On line 26, `publish` takes one item.
The part after the colon names the result, `publishedAt`, and its
type, `Time`. On line 28, `refuses` introduces a *refusal code*,
`NotADraft`. Your implementation checks the condition after `when`
to decide whether to return that code.

A *query* reads the data. On line 34, `optional` means `status` can
return one status or none. On line 35, `many` means `published` can
return any number of rows. Each row pairs an item with its publication
time.

## Print the Rust for one concept

Use Rust 1.100 and a C compiler. The parser uses native code to
check how much stack space remains. For the formatting shown here,
install `rustfmt` with `rustup component add rustfmt --toolchain 1.100`.
If the generator cannot find `rustfmt`, it prints
[unformatted Rust](docs/reference.md#formatting).

Run the generator on the original file from the workspace root.

```sh
cargo run --quiet -p codegen -- fixtures/concepts/examples/Publishing.concept
```

The command prints [one Rust file](../../fixtures/concepts/examples/Publishing.rs.expected)
to standard output. The excerpts below come from its `state_access`
module. The file re-exports the module's public types and traits.

### What Rust checks

You supply the Rust types for values such as `Time` in a handwritten
`values` module beside the generated code. Publishing's
[values.rs](../codegen-tests/src/publishing/values.rs) re-exports
`Time` from the [engine](../engine/README.md), the crate that stores
the data and runs the operations. The generator uses `values::Time`
in the enum that stores an item's status.

```rust
    pub enum ItemStatus {
        Draft,
        Published { published_at: values::Time },
        Archived,
    }
```

Rust requires a time when you construct `ItemStatus::Published`.
Replacing it with `ItemStatus::Archived` drops the time, as the
principle on lines 8 through 11 requires.

### What you implement

The generator puts the refusal condition in a doc comment on
the enum variant. The [`publish` implementation](docs/how-it-works.md#who-checks-that-the-item-is-a-draft)
returns that variant for a missing item or any status other than `Draft`.

```rust
    pub enum PublishRefusal {
        /// the item is not a draft
        NotADraft,
    }
```

The engine can run several calls in one transaction, a *flow*.
Each call borrows the flow and the concept's state for the lifetime
marked `'_`. An action gets read and write access through `Tx`.
A query gets read-only access through `ReadTx`.

The `Actions` trait uses `Item` for the identity. Both `draft` and
`resetDraft` declare no outputs, so their success type is `()`.
The refusal on line 24 gives `draft` a `Result<(), DraftRefusal>`.
Each action that can refuse gets its own refusal enum. On line 25,
`resetDraft` declares no refusals, so `reset_draft` returns `()`.
The action description supplies only the doc comment.

```rust
    pub trait Actions {
        /// the item becomes a draft
        fn draft(&self, tx: &mut Tx<'_>, item: Item) -> Result<(), DraftRefusal>;
        fn reset_draft(&self, tx: &mut Tx<'_>, item: Item) -> ();
        /// the draft becomes published, and publishedAt is now
        fn publish(&self, tx: &mut Tx<'_>, item: Item) -> Result<values::Time, PublishRefusal>;
        /// the published item becomes archived
        fn archive(&self, tx: &mut Tx<'_>, item: Item) -> Result<(), ArchiveRefusal>;
    }
```

In `Queries`, the generator uses the enum `Status` for the three
status values without the time. For `published`, it generates a
`PublishedRow` struct with fields `item: Item` and
`published_at: values::Time`.

```rust
    pub trait Queries {
        fn status(&self, tx: &ReadTx<'_>, item: Item) -> ::std::option::Option<Status>;
        fn published(&self, tx: &ReadTx<'_>) -> ::std::vec::Vec<PublishedRow>;
    }
```

## Fix a refusal code that starts with a lowercase letter

An italic name such as *Lowercase refusal* identifies a variant,
an edited copy of [Publishing](#publishing). The filename before
`.concept` must match the concept name.

1. Copy the original to a new file named `Publishing.concept` in
   the workspace root. This command preserves the line numbers and
   prints nothing on success.

   ```sh
   cp fixtures/concepts/examples/Publishing.concept Publishing.concept
   ```

2. In the copy, change `refuses NotADraft` on line 28 to
   `refuses notADraft`. This is *Lowercase refusal*.

3. Run the generator on the copy.

   ```sh
   cargo run --quiet -p codegen -- Publishing.concept
   ```

The command fails with empty standard output. It prints the position
of the lowercase letter and the error to standard error.

```text
Publishing.concept:28:13: The refusal code `notADraft` must start with an uppercase letter.
```

1. Change `notADraft` back to `NotADraft` on line 28.
2. Run `cargo run --quiet -p codegen -- Publishing.concept` again.

The command prints the same Rust file as before and nothing to
standard error. The file starts with these lines.

```rust
// @generated by sync-engine codegen. Do not edit.
// Let an item be prepared in private, made public, and later withdrawn.
// Include next to the concept's handwritten `values` module.
```

## Using the generated file

A [Cargo build script](docs/reference.md#cargo-build-scripts) can
call `codegen::build` to check `.concept` files and write one Rust
module per concept. For Publishing, the generator writes
`publishing.rs` in Cargo's output directory, `OUT_DIR`. The handwritten
[Publishing module](../codegen-tests/src/publishing/mod.rs) includes
that file and implements both traits for a struct named `Publishing`.

```rust
pub mod values;

include!(concat!(env!("OUT_DIR"), "/publishing.rs"));
```

An [app](../app/README.md) names the concepts it uses and supplies
their parameters. In [`codegen-tests`](../codegen-tests/),
[Blog.app](../../fixtures/apps/examples/Blog.app) uses Posting to keep
posts and their authors. Blog supplies each post's identity as
Publishing's `Item`.

A [composition](../composition/README.md) describes how the app calls
its concepts. A *request* is a composition that callers can invoke at
an address. In Blog's [requests.composition](../../fixtures/compositions/examples/blog/requests.composition),
the `publish` request checks that the caller is the author before
calling `Publishing.publish` with the post as the item.

The [Blog build script](../codegen-tests/build.rs) calls
`codegen::build_app` to write one Rust module per concept and an
application module, `app.rs`. The generator builds `app.rs` from
the checked concepts, their Rust interfaces, `Blog.app` and all
of Blog's [compositions](../../fixtures/compositions/examples/blog/).
The [`crate::blog` module](../codegen-tests/src/blog/mod.rs) includes
`app.rs`.

The picture shows some of Blog's build inputs. Read it left to right
for the build. Then follow the blue arrow from the generated
`App::publish` to the handwritten action it calls at run time.

![Some of Blog's build inputs. Publishing.concept alone generates publishing.rs, which crate::publishing includes beside the handwritten values.rs and the impl Actions and impl Queries for Publishing. The checked Publishing concept, Blog.app and requests.composition, among Blog's other inputs, generate app.rs, which crate::blog includes. At run time its App::publish calls Actions::publish on the handwritten impl Actions for Publishing.](docs/images/blog-build.svg)

## Further reading

[How the generator works](docs/how-it-works.md) follows an item through
publication and shows where the app handles a refusal.
The [reference](docs/reference.md) covers the build functions, commands
and generated Rust interfaces. The [design notes](../../notes/engine/04-codegen.md)
explain the mapping from SSF to Rust.

## Development

These workspace commands check the generator and its output. The
[snapshot tests](tests/snapshots.rs) compare the formatted Rust with
the checked-in `.rs.expected` files. The last column shows one test
line or the end of the path Cargo prints after `Generated`.

| Command | What to check | Output excerpt |
| --- | --- | --- |
| `cargo test -p codegen` | The [tests](tests/) pass, including diagnostics and snapshots. | `test the_printed_example_modules_match_the_expected_rust ... ok` |
| `cargo test -p codegen-tests` | The [example implementations](../codegen-tests/src/) compile and the tests pass. | `test principles::publishing_keeps_the_time_only_while_published ... ok` |
| `cargo doc -p codegen --no-deps` | The generated page in the target directory lists `build` and `build_app`. | `doc/codegen/index.html` |
