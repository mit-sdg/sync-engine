# codegen-tests

`codegen-tests` is a test crate for the Rust code that
[`codegen`](../codegen/README.md) generates. It compiles that code
alongside [handwritten implementations](src/) of the generated traits.

A `.concept` file describes one *concept*, a part of an app with its own
data and operations. Its `principle` section gives an example of how
the concept works. Test authors choose which parts of the example to
check and write the assertions in the [Rust principle tests](src/principles.rs).

## Publishing

[Publishing](../../fixtures/concepts/examples/Publishing.concept) describes
what happens to a post as its author drafts, publishes and archives it.

```text
-- Publishing.concept

concept Publishing [Item]

purpose
  Let an item be prepared in private, made public, and later withdrawn.

principle
  Ari drafts a post; nobody else can see it. She publishes it, and it becomes
  visible, with the time it was published. Later she archives it: it is no
  longer visible, and it no longer has a published time.

state
  a set of Items with
    a Status that is
      Draft, Published, or Archived

  a set of Published Items with
    a publishedAt Time

actions
  draft(Item)
    the item becomes a draft
    refuses AlreadyKnown when the item is already in the concept
  resetDraft(Item)
  publish(Item) : (publishedAt: Time)
    the draft becomes published, and publishedAt is now
    refuses NotADraft when the item is not a draft
  archive(Item)
    the published item becomes archived
    refuses NotPublished when the item is not published

queries
  status(Item) : optional (Status)
  published() : many (Item, publishedAt: Time)
```

The brackets in `Publishing [Item]` declare a *parameter*, a type the
app supplies. The [Blog app](docs/what-the-tests-check.md#how-does-blog-get-a-draft)
binds `Item` to its post type, `Posting.Post`. The standalone
[principle test](src/principles.rs) allocates an identity and calls
`Item::bind` to use it as an `Item`. The item is still outside the set
`Items`.

Each member of `Items` has a `status` field. The declaration
`a Status that is` omits the field name, so the [concept reader](../concept/README.md)
lowercases the first letter of `Status` to get `status`. The type
`Status` is a *classification*, a fixed list of possible values.
Each value selects a subset of `Items` called a *stage*. The
`Published Items` stage contains exactly those items whose status is
`Published`. Only those items have a `publishedAt` field.

An action can change state. A query reads it. The generator turns the
`actions` and `queries` sections into the Rust traits `Actions` and
`Queries`. The [handwritten implementation](src/publishing/mod.rs)
decides when to refuse an action and which rows a query returns.

The test follows one item. The `status(Item)` query returns `None`
until `draft` adds the item to `Items`. It then returns the item's
status, starting with `Some(Status::Draft)`. The test checks that
`published()` lists the item with its publication time only while its
status is `Published`. Neither query takes a viewer, so the test
doesn't check who can see Ari's post.

## Run the Publishing test

The workspace requires Rust 1.100 and a C compiler. The `pest` parser
uses native code to check how much stack space remains. Run the test
from the workspace root.

```sh
cargo test -p codegen-tests --lib \
  principles::publishing_keeps_the_time_only_while_published -- --exact
```

The test runner prints the name and result.

```text
running 1 test
test principles::publishing_keeps_the_time_only_while_published ... ok
```

The [test](src/principles.rs) chooses the time of each *flow*, a
transaction in the [engine's store](../engine/README.md). At startup,
the test checks the refusal from `publish` inside the flow, calls
`draft` and returns `Ok(item)`. The store commits the draft. In flows
41, 43 and 45 the test returns the action's error to the store, which
rolls back the flow and reports the refusal.

The table shows what the test checks before and after publication.

| Flow time | What the test checks |
| --- | --- |
| 0 (startup) | The item has no status. `publish` refuses with `NotADraft`. Then `draft` succeeds. |
| 41 | A second `draft` refuses with `AlreadyKnown`. |
| 42 | The status is `Draft` and `published()` returns no rows. Then `publish` returns 42. |
| 43 | Another call to `publish` refuses with `NotADraft`. |
| 44 | The status is `Published` and `published()` returns one row with the item and time 42. Then `archive` succeeds. |
| 45 | A second `archive` refuses with `NotPublished`. |
| 46 | `published()` returns no rows and the status is `Archived`. |

## Development

These workspace commands check the crate and build its Rust documentation.

| Command | Expected result |
| --- | --- |
| `cargo test -p codegen-tests` | The unit tests, [integration tests](tests/) and documentation tests pass. |
| `cargo doc -p codegen-tests --no-deps` | Cargo prints `Generated` followed by the path to `doc/codegen_tests/index.html` in the target directory. |

A `compile_fail` documentation test passes when the compiler rejects
the example. This one [omits the required action methods](docs/what-the-tests-check.md#can-a-query-change-an-item).

```text
test crates/codegen-tests/src/publishing/mod.rs - publishing::Publishing (line 9) - compile fail ... ok
```

### Store benchmark

[Reviewing](../../fixtures/concepts/examples/Reviewing.concept) lets
several people review the same item. Run the [benchmark](examples/store.rs)
to time three operations on reviews.

```sh
cargo run --release -p codegen-tests --example store
```

The benchmark appends 50,000 reviews spread evenly over 1,000 items
and commits them in one flow. In the next flow, it looks up reviews
by item with 2,000 calls to the generated `by_item` method. Each lookup
finds 50 reviews. If the total differs from 100,000, the benchmark stops
before printing the lookup time.

The last timing covers 10,000 flows. Each reads one review by ID with
`get`, increments its rating with `set_rating` and commits the change.

Timings vary by run.

```text
append 50000 reviews and commit: 843.369657ms
2000 item lookups (100000 matches): 19.23855ms
10000 read/edit/commit flows: 97.391383ms
```

## Further reading

[What the tests check](docs/what-the-tests-check.md) shows which mistakes
the Rust compiler catches, how to reproduce a failed principle test and
how the Blog app creates a draft. The design notes cover
[generated Rust](../../notes/engine/04-codegen.md) and
[transactions](../../notes/engine/05-store.md).
