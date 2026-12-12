# codegen-tests

`codegen-tests` is a test crate for the Rust code that
[`codegen`](../codegen/README.md) generates. It compiles that code
alongside [handwritten implementations](src/) of the generated traits.

A `.concept` file describes one *concept*, a part of an app with its own
data and operations. Its `principle` section gives an example of how
the concept works. The [principle tests](src/principles.rs) check the
handwritten implementations against the [example concepts](../../fixtures/concepts/examples/).

## Publishing

The principle test for [Publishing](../../fixtures/concepts/examples/Publishing.concept)
checks that an item keeps its publication time only while published.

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

The app supplies the identity of each `Item`. The `status` field has a
fixed list of possible values, a *classification* called `Status`.
Each value selects a subset of `Items` called a *stage*. The
`Published Items` stage contains exactly those items whose status is
`Published`. Its declaration adds a field, `publishedAt`, to those items.

An action can change state. A query reads it. The generator turns the
`actions` and `queries` sections into the Rust traits `Actions` and
`Queries`. The [handwritten implementation](src/publishing/mod.rs)
decides when to refuse an action and which rows a query returns.

`resetDraft(Item)` has only a signature, with no description or refusal.
Its Rust method, `reset_draft`, sets the item's status to `Draft`.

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
transaction in the [engine's store](../engine/README.md). The table
shows the checks in order, starting with the flow that creates the draft.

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
| `cargo doc -p codegen-tests --no-deps` | Cargo generates `doc/codegen_tests/index.html` in the target directory. |

### Store benchmark

[Reviewing](../../fixtures/concepts/examples/Reviewing.concept) lets
several people review the same item. The [benchmark](examples/store.rs)
uses its generated `by_item` method to look up all reviews for one item.

```sh
cargo run --release -p codegen-tests --example store
```

With 50,000 reviews spread evenly over 1,000 items, each lookup finds
50 reviews. The benchmark expects 100,000 matches across 2,000 lookups.
If the total differs, the benchmark stops before printing the lookup
time. The failed assertion shows the actual count as `left` and
`100000` as `right`.

Timings vary by run.

```text
append 50000 reviews and commit: 771.536595ms
2000 item lookups (100000 matches): 15.797993ms
10000 read/edit/commit flows: 83.486012ms
```

## Further reading

[What the tests check](docs/what-the-tests-check.md) shows which mistakes
the Rust compiler catches, how to reproduce a failed principle test and
how the Blog app creates a draft. The design notes cover
[generated Rust](../../notes/engine/04-codegen.md) and
[transactions](../../notes/engine/05-store.md).
