# What the tests check

In [Publishing](../README.md#publishing), the Rust compiler uses the
generated types to check that only a published item carries a publication
time. The [principle test](../README.md#run-the-publishing-test) checks
which time the `published()` query returns.

## Where does the publication time go?

The [generated Rust](../../../fixtures/concepts/examples/Publishing.rs.expected)
defines two enums for the `Status` classification.
`Status` lists the values `Draft`, `Published` and `Archived`. The
`status(Item)` query returns `Option<Status>`, with `None` for an item
outside `Items`.

The second enum stores the status and any stage fields together.
Its name, `ItemStatus`, combines the member type `Item` with the
classification `Status`. Only the `Published` variant has a field.

The handwritten [`values` module](../src/publishing/values.rs) supplies
the Rust types for values named in the concept file. It re-exports
`engine::Time` as `values::Time` for the `publishedAt` field.

```rust
pub enum ItemStatus {
    Draft,
    Published { published_at: values::Time },
    Archived,
}
```

The [`publish` action](../src/publishing/mod.rs) must supply a time to
construct `ItemStatus::Published`. The `status` query calls `kind()` on
that value to get `Status::Published` without the time. The `archive`
action drops the time when it replaces the stored value with
`ItemStatus::Archived`.

## Can a query change an item?

The generator defines two types for accessing Publishing's state in a
[flow](../README.md#run-the-publishing-test). Methods on `Actions` take
`&mut Tx` and can change state. Methods on `Queries` take `&ReadTx`.
For a query, `tx.items()` returns an `ItemsRead` with read access only.

Two [documentation tests](../src/publishing/mod.rs) pass when the compiler
rejects the examples. One omits every required action method. The other
tries to remove an item in the `status` query. To see the compiler output,
run this command from the workspace root.

```sh
cargo test -p codegen-tests --doc publishing::Publishing -- --nocapture
```

These excerpts show which line the compiler rejects in each test.

```text
error[E0046]: not all trait items implemented, missing: `draft`, `reset_draft`, `publish`, `archive`
  --> crates/codegen-tests/src/publishing/mod.rs:13:1
   |
13 | impl Actions for Incomplete {}
```

```text
error[E0599]: no method named `remove` found for struct `ItemsRead<'a>` in the current scope
  --> crates/codegen-tests/src/publishing/mod.rs:23:20
   |
23 |         tx.items().remove(item);
```

## What if the query returns the time of the read?

The [principle test](../src/principles.rs) publishes the item at time
42 and reads it at time 44. In both calls, `tx.now()` returns the time
of the current flow. The compiler accepts either time in `PublishedRow`,
the generated type for one row of `published()`.

To try an incorrect implementation, temporarily edit the `published`
method in [`src/publishing/mod.rs`](../src/publishing/mod.rs). Replace
`*published_at` with `tx.now()` in the result row.

```rust
Some(PublishedRow {
    item,
    published_at: tx.now(),
})
```

Run the Publishing test from the workspace root.

```sh
cargo test -p codegen-tests --lib \
  principles::publishing_keeps_the_time_only_while_published -- --exact
```

The compiler warns that `published_at` is unused. The test fails when
it compares the time in the row (left) with the time `publish` returned
(right).

```text
assertion `left == right` failed
  left: Time(44)
 right: Time(42)
```

Restore the expression that copies the stored time.

```rust
Some(PublishedRow {
    item,
    published_at: *published_at,
})
```

Run the same command again to see the [passing result](../README.md#run-the-publishing-test).

The picture compares the two implementations of `published()`.
The number above each column is the flow's time. Startup creates the
draft before flow 41. Read down each column for the starting status,
any queries and then any action. Gray action names mark refusals,
with the refusal code below each name.

The `*published_at` and `tx.now()` rows show what each implementation
would return. A blank means the test skips the query. `[]` means the
query returns no rows. The `tx.now()` run stops before `archive` in
flow 44, so its result in flow 46 is hypothetical.

![After startup, draft, publish and archive each refuse a repeat call. The test calls published() in flows 42, 44 and 46. Only flow 44 has a row. Copying published_at gives (item, 42) and tx.now() gives (item, 44).](images/publishing-flows.svg)

## How does Blog get a draft?

The principle test calls `draft` itself. In the Blog app, a post can
become a draft as soon as its author creates it.

An `.app` file lists the concepts an app uses and binds their parameters
to types. [Blog.app](../../../fixtures/apps/examples/Blog.app) binds
Publishing's `Item` to a `Post` from [Posting](../../../fixtures/concepts/examples/Posting.concept),
the concept that stores posts.

A *composition* describes how concepts work together. Blog's
[`.composition` files](../../../fixtures/compositions/examples/blog/)
connect `Posting.create` to `Publishing.draft`.

A *request* is an operation the app offers to callers.
Blog's [`createPost` request](../../../fixtures/compositions/examples/blog/requests.composition)
calls `Posting.create` to add a post to `Posting.Posts`.

A *reaction* can run in response to an action. The
[`DraftNewPosts` reaction](../../../fixtures/compositions/examples/blog/reactions.composition)
passes the new post's identity to `Publishing.draft`.

```text
reaction DraftNewPosts
  when Posting.create() : (post)
  then Publishing.draft(item: post)
```

A *view* reads app state. The [`isDraft` view](../../../fixtures/compositions/examples/blog/views.composition)
calls `Publishing.status` to check whether the post has status `Draft`
in `Publishing.Items`.

The [Blog tests](../src/blog/tests.rs) also call `Posting.create` directly
through `without_reactions`, a generated method on the Blog app that
skips reactions. The picture shows why `isDraft` returns `true` for the
post from `createPost` and `false` for the post from the direct call.

![Both paths add a post to Posting.Posts. Only createPost adds the post to Publishing.Items as a draft, so isDraft returns true for createPost and false for the direct call.](images/blog-draft-paths.svg)

## Changing the tests

To check another step in Publishing's principle, add an assertion to
the [principle test](../src/principles.rs). The [handwritten methods](../src/publishing/mod.rs)
define how the actions and queries behave. To change a generated type,
edit the [concept file](../../../fixtures/concepts/examples/Publishing.concept)
or the [generator](../../codegen/README.md).

The [build script](../build.rs) calls `codegen::build_app` for the
[example concepts](../../../fixtures/concepts/examples/). It also passes
`Blog.app` and the directory of Blog's `.composition` files.
The generator checks each concept with [`concept::read`](../../concept/README.md)
and writes one Rust file per concept plus `app.rs` in Cargo's build
output directory (`OUT_DIR`). The [Blog module](../src/blog/mod.rs)
includes `app.rs`.

To compile a new example, declare its module in [`src/lib.rs`](../src/lib.rs).
Include the generated file alongside the handwritten value types as
[Publishing](../src/publishing/mod.rs) does.

```rust
pub mod values;

include!(concat!(env!("OUT_DIR"), "/publishing.rs"));
```

Each concept module that Blog uses implements its own `Actions` and
`Queries` traits. The [Blog tests](../src/blog/tests.rs) pass those
implementations to the app at startup.

Tests can also write through `Tx` without calling actions.
[Reviewing](../README.md#store-benchmark) implements only `Queries`.
Its [tests](../src/reviewing/tests.rs) call `append` on `tx.reviews()`
to add reviews. [Vouching](../src/vouching/mod.rs) implements neither
trait. Its [tests](../src/vouching/tests.rs) call `set` on `tx.users()`
to give a user a reputation.

The [local concepts](../concepts/) are test inputs specific to this
crate. The build script calls `codegen::build` separately for the
[fixtures](../concepts/fixtures/) and for each version of the local
concept [Review](../concepts/persistence/). Tests use one version of
Review to write rows to a journal (a log of changes) and the other
to load them.

Use the table to find a test by the behavior it checks.

| Test topic | Where to look |
| --- | --- |
| Comparing generated Rust with the saved output for each example | [Snapshot tests in `codegen`](../../codegen/tests/snapshots.rs) |
| Actions and queries for Publishing, Flagging and Sessioning | [Principle tests](../src/principles.rs) |
| Requests and reactions across concepts | [Blog tests](../src/blog/tests.rs) |
| Blog requests over HTTP | [Tests in `transport-http`](../../transport-http/tests/http/) |
| Encoding `published_at` as `publishedAt` | [Encoding tests](../src/wire_tests.rs) |
| Fields whose names could clash with generated names | [Tests for the local concept NameChecks](../src/name_checks/tests.rs) |
| Rolling back writes across concepts | [Tests for the local concept StoreChecks](../src/store_checks/tests.rs) |
| Looking up reviews by item after a rollback | [Reviewing tests](../src/reviewing/tests.rs) |
| Saving and loading Blog rows through the journal, including the publication time | [Blog row tests](../tests/blog_persistence_codec.rs) |
| Loading rows after renaming `title` to `label` and requiring distinct labels with `unique` | [Tests for the local concept Review](../tests/persistence_transitions.rs) |
