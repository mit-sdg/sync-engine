# How the generator works

A concept file specifies a Rust interface. Some rules become types
that Rust checks at compile time. Others need a decision in the
implementation each time the app calls an action.

## Who creates the items?

[Publishing](../README.md#publishing) uses items that already have
identities elsewhere in the app. This is the header from the README.

```text
 3 | concept Publishing [Item]
```

The brackets make `Item` a parameter. The app supplies the identity
and Publishing stores a *row*, the fields it keeps for one item in
`Items`. The generator calls the identity `Item` and the row
`ItemFields`. It uses the engine's `wire_fields!` macro to declare
the struct and specify how to encode its fields. Here `ItemStatus`
is the enum that stores the status and any fields specific to it.

```rust
    ::engine::wire_fields! {
        @stored;
        #[derive(Clone, PartialEq, Eq)]
        pub struct ItemFields {
            status: ItemStatus => required("status"),
        }
    }
```

The app can ask for an item's status before anyone drafts it.
Publishing's `status` query therefore takes an `Item`, looks for
a row and returns `None` if the item has no row.

### What if Publishing creates the items?

Each variant edits the same Publishing file. Its name appears in
italics. In *Local items*, this header replaces line 3.

```text
 3 | concept Publishing
```

Without the parameter, Publishing owns the set and allocates
identities. Now `Item` names the row and `ItemId` names the identity.
When you build an app with this variant, `codegen` writes the code
that calls Publishing in `app.rs`. Before it calls `status`, that
code checks that the item belongs to the set. The lookup gives
the query a *row view*, an `ItemView` that borrows the row. The query
can read the status and call `id()` without a second lookup.

An action receives `tx` of type `&mut Tx<'_>`. The `Tx` borrows
Publishing's state and the current engine transaction (the *flow*).
The table compares the two headers using `items` for `tx.items()`,
the action's access to the set.

| Operation | Publishing | Local items |
| --- | --- | --- |
| Identify an item | `Item` | `ItemId` |
| Store a row | `items.set(item, ItemFields { status })` | `items.add(Item { status })` returns a new `ItemId` |
| Pass the input to `status` | `Item` | `ItemView<'_>` |

If the lookup fails in *Local items*, the app returns `None`
because `status` allows zero rows. The same
[membership check](reference.md#membership-checks) applies to action
inputs. Even `draft(Item)` requires an existing item in this variant.
For a missing item the app returns the generated refusal `ItemNotFound`
before the action runs.

## Why are there two status enums?

In the original Publishing, `status` answers which stage an item
belongs to. The stored row also needs the publication time while the
item is published. The generator separates the query result from the
stored field so the query can return `Published` without a time.

These lines define the classification (the possible status values)
and give the `Published Items` stage its own field.

```text
15 |     a Status that is
16 |       Draft, Published, or Archived
17 |
18 |   a set of Published Items with
19 |     a publishedAt Time
```

The query returns an optional `Status`. The stored field
`ItemFields.status` uses `ItemStatus`. Publishing's handwritten
[`values` module](../../codegen-tests/src/publishing/values.rs)
supplies `Time`.

```rust
    pub enum Status {
        Draft,
        Published,
        Archived,
    }

    #[derive(Clone, PartialEq, Eq)]
    pub enum ItemStatus {
        Draft,
        Published { published_at: values::Time },
        Archived,
    }
```

The [implementation of `status`](../../codegen-tests/src/publishing/mod.rs)
calls `kind()` on the stored field to get the classification value.
The `published` query returns a row with the item and its time for
each published item.

The [engine's `Time`](../../engine/src/flow.rs) wraps a `u64`.
The picture follows an item published at `Time(42)` to show which
query returns that time and what changes when the author archives it.

![After draft, publish at time 42, and archive, the stored ItemFields.status is ItemStatus::Draft, ItemStatus::Published with published_at Time(42), and ItemStatus::Archived. kind() turns each into Status::Draft, Status::Published, or Status::Archived without the time. Only the published item gives published() a row, and the row carries the stored Time(42).](images/status-enums.svg)

## Who checks that the item is a draft?

The handwritten action checks the `refuses` clause in Publishing.

```text
26 |   publish(Item) : (publishedAt: Time)
27 |     the draft becomes published, and publishedAt is now
28 |     refuses NotADraft when the item is not a draft
```

The [engine's store](../../engine/README.md) supplies the flow.
The app calls `state.tx(flow)` to borrow the flow and Publishing's
state for the duration of the call. In the
[implementation](../../codegen-tests/src/publishing/mod.rs),
`tx.now()` returns the flow's time.

Even with write access, `items.get(item)` returns an optional row
view, `Option<ItemFieldsView<'_>>`. The call to `as_ref()` borrows
the view so `map` can call the getter `ItemFieldsView::status`,
which takes `&self`. The action writes through the setter
`set_status` so the engine can track the change.

```rust
    fn publish(&self, tx: &mut Tx<'_>, item: Item) -> Result<values::Time, PublishRefusal> {
        let published_at = tx.now();
        let mut items = tx.items();
        if !matches!(
            items.get(item).as_ref().map(ItemFieldsView::status),
            Some(ItemStatus::Draft)
        ) {
            return Err(PublishRefusal::NotADraft);
        }
        items.set_status(item, ItemStatus::Published { published_at });
        Ok(published_at)
    }
```

This check rejects an unknown item as well as an item with a
different status. The [principle test](../../codegen-tests/src/principles.rs)
exercises both cases by trying to publish before drafting and again
after publication.

## How does a query find the published items?

The engine keeps an index of the items in each stage. The `published`
query can read the index for `Published Items` without scanning the
whole set.

The generated `State` holds a table of rows for `Items`. When
`State::new` creates the table, it gives the engine this closure.
The engine passes a row and a recorder called `facts` to the
closure. The closure records membership under a key for each stage,
such as `PUBLISHED_ITEMS`.

```rust
                move |row, _, _, facts| match &row.status {
                    ItemStatus::Draft => {
                        facts.member_of(DRAFT_ITEMS);
                    }
                    ItemStatus::Published { .. } => {
                        facts.member_of(PUBLISHED_ITEMS);
                    }
                    ItemStatus::Archived => {
                        facts.member_of(ARCHIVED_ITEMS);
                    }
                },
```

The engine updates the index from those facts. The query borrows the
flow and state through `ReadTx` for read-only access. It calls
`tx.items().published()` to get the identities from the index, then
reads each row to pair the identity and time in a `PublishedRow`.
When `archive` replaces the status, the engine removes the item
from the index for `Published Items`.

### Why must stored values stay unchanged through shared references?

The engine uses writes such as `set_status` to update indexes and
keep an [undo log](../../../notes/engine/05-store.md), a record of
the changes it needs to reverse if a flow fails. Changing a value
through a getter would bypass both. In your `values` module, keep
stored data immutable through shared references. For example, avoid
`Cell` and `RefCell` in stored values.

## How does an app call the action?

The Blog app in [`codegen-tests`](../../codegen-tests/) publishes
posts. [Posting](../../../fixtures/concepts/examples/Posting.concept)
creates each `Post` and keeps its author and body. The query
`Posting.postDetails` returns those two fields if the post exists.

### Which posts can Publishing use?

An app names each use of a concept, called an *instance*. These
lines from [Blog.app](../../../fixtures/apps/examples/Blog.app)
show two instances of Posting and the binding for Publishing's
`Item` parameter. Both instances take authors from Accounting's
set of users.

```text
  Posting [Author = Accounting.User]
  Publishing [Item = Posting.Post]
```

```text
  Posting as Announcements [Author = Accounting.User]
```

The two instances share a Rust module and have separate state.
Blog uses `PostingPostId` for posts from `Posting` and
`AnnouncementsPostId` for posts from `Announcements`. The binding
`Item = Posting.Post` selects the first instance.

### Who may publish a post?

A *composition* describes how the app uses its instances. A *request*
is a composition that callers can invoke at an address. Blog's
[publish request](../../../fixtures/compositions/examples/blog/requests.composition)
uses a *view*, a read-only operation defined by the app.
The [`signedInUser` view](../../../fixtures/compositions/examples/blog/views.composition)
looks up the user for a session token.

```text
 6 | request publish(token, post) at "/posts/publish"
 7 |   user = signedInUser(token) otherwise NotSignedIn
 8 |   details = Posting.postDetails(post) otherwise PostMissing
 9 |   check details.author is user otherwise Forbidden
10 |   publishedAt = Publishing.publish(item: post)
11 |     on NotADraft: fail AlreadyPublished
12 |   answer (publishedAt)
```

Each `otherwise` names the error to return if a lookup finds nothing
or the author check fails. Only the author reaches `Publishing.publish`.
On success, `answer` returns the time to the caller.

The [app reader](../../app/README.md) checks the binding. The
[composition checker](../../composition/README.md) checks the request
against the instances and their operations. From these results
`codegen::build_app` generates `App::publish` in `app.rs`.

The generated method accepts a post of type `PostingPostId`.
At the action call, `post.into()` converts it to an `engine::Ref`,
the engine's representation of an identity.
`crate::publishing::Item::bind(post.into())` wraps that same
identity in Publishing's `Item` type.

### What does a refusal undo?

Before calling the action, the generated code saves a position in
the undo log, a *savepoint*, with `let mark = flow.savepoint();`.
Blog handles `NotADraft` in two steps.

1. The engine calls `flow.undo_to(mark)` to undo the action's writes.
   The request can still handle the refusal.
2. The request handles it with `on NotADraft: fail AlreadyPublished`.
   The engine rolls back the whole request, including any earlier
   writes, and Blog returns `AlreadyPublished`.

An engine *fault* means the flow cannot proceed. If the action
records a fault and also returns `NotADraft`, the
[engine](../../engine/src/application.rs) reports the fault. The
request skips the refusal handler.

## When do reactions run?

A *reaction* can specify work to do when an action succeeds.
A `when` reaction runs in the same flow as the action. In Blog's
[reactions](../../../fixtures/compositions/examples/blog/reactions.composition),
creating a post also drafts it in that flow.

```text
 7 | reaction DraftNewPosts
 8 |   when Posting.create() : (post)
 9 |   then Publishing.draft(item: post)
```

An `after` reaction runs in a separate flow after the original flow
commits. Blog uses one to categorize a published post.
`Topics` is Blog's name for the
[Categorizing](../../../fixtures/concepts/examples/Categorizing.concept)
instance. It lists categories with `categories` and adds a post to a
category with `add`. A *computation* is a Rust function
that a composition can call. Blog's [`labelFor`](../../codegen-tests/src/blog/mod.rs)
takes a post body and publication time and returns a category name.

```text
25 | reaction LabelPublishedPosts
26 |   after Publishing.publish(item: post) : (publishedAt)
27 |   where
28 |     each topic in Topics.categories()
29 |     details = Posting.postDetails(post)
30 |     topic.name is labelFor(details.body, at: publishedAt)
31 |   then Topics.add(topic.category, item: post)
```

When `publish` succeeds, the generated code queues the post and
time in the request's flow. The `AfterRun` enum holds this pair
in its `LabelPublishedPosts` variant. If the engine rolls back the
flow, it discards the queued run.

After commit, `app.run_after(now, seed)` drains the queue in
separate flows. For this run it evaluates `where` to find matching
categories, then calls `Topics.add` for each match.

The picture shows where the request ends and the reaction begins.
The engine rolls back the request for all four errors shown,
including `AlreadyPublished`.

![The publish request takes a PostingPostId, checks the signed-in user, the post and its author, binds the post to crate::publishing::Item, takes a savepoint, and calls Actions::publish. The engine rolls back the request for NotSignedIn, PostMissing and Forbidden. On NotADraft it undoes the action to the savepoint, then rolls back the request for AlreadyPublished. On success the request stores ItemStatus::Published with published_at, queues LabelPublishedPosts with the same time, and answers with it. After the commit, run_after selects the matching topics in a separate flow and calls Topics.add.](images/publish-request.svg)

## Changing the generator

If you work on `codegen`, start with its input, the *schema*.
The [concept reader](../../concept/README.md) resolves names and
types to produce this description of the data and operations.
The build stops on reader errors, even if the
reader returns a [partial schema](../../concept/docs/reference.md#partial-schemas).

The concept renderer generates Rust text from the schema. First
it builds a `Model` that groups the fields and uniqueness constraints
of each declaration in a `Block`. The block for `Items` uses a table.
The block for `Published Items` points to the `Published` variant
of the `status` field. For a [set field](reference.md#collection-fields)
such as tags on an item, one block describes the fields of an item
and tag pair. It points back to the item and its `tags` field.

The concept renderer [resolves name collisions](reference.md#rust-names)
and returns its chosen names in an `Interface` alongside the Rust
text. `build_app` keeps one interface per concept. The app renderer
uses the recorded names for calls to every instance.

Use this map to find the code that owns each decision.

| To change | Start here |
| --- | --- |
| Commands, concept checks or formatting | [Command](../src/main.rs), [input](../src/input.rs) and [messages](../src/errors.rs) |
| File discovery, output collisions or cleanup | [Build](../src/build.rs) and [app inputs](../src/application/input.rs) |
| Rust names and the interface shared with the app | [Names](../src/names.rs), [model](../src/model.rs) and [renderer](../src/render.rs) |
| Classification values, stage fields or call signatures | [Classifications](../src/classifications.rs), [renderer](../src/render.rs) and [signatures](../src/signatures.rs) |
| State creation, row views or collection fields | [State](../src/state.rs), [access](../src/access.rs) and [collections](../src/collections.rs) |
| Index entries and reverse lookups | [Facts](../src/facts.rs) and [identity lookups](../src/identity_lookups.rs) |
| Encoding or the description of stored state | [Wire](../src/wire.rs) and [persistence](../src/persistence.rs) |
| App startup, types or concept calls | [Application](../src/application.rs), [types](../src/application/types.rs), [calls](../src/application/calls.rs) and [direct calls](../src/application/direct.rs) |
| Request and view bodies | [Requests](../src/application/requests.rs), [views](../src/application/views.rs), [steps](../src/application/steps.rs) and [expressions](../src/application/expressions.rs) |
| Reaction selection, execution or queued runs | [Selection](../src/application/selection.rs), [reactions](../src/application/reactions.rs) and [after](../src/application/after.rs) |

The [mapping tests](../tests/mapping.rs) check individual Rust names
and signatures. The [concept](../tests/snapshots.rs) and
[app](../tests/application.rs) snapshot tests compare whole files.
For a deliberate change to generated text, set `UPDATE_EXPECTED=1`
on the relevant snapshot test and review the diff. The app test also
updates [Blog's flow tree](../../../fixtures/compositions/examples/blog/flow-tree.txt).
