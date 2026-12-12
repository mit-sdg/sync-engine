# How the generator works

A `.concept` file specifies a Rust interface. Some rules become types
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

The *Local items* variant changes only the header on line 3 to show
how ownership affects the generated signatures.

```text
 3 | concept Publishing
```

Without the parameter, Publishing owns the set and allocates
identities. Now `Item` names the row and `ItemId` names the identity.
Before calling `status`, the generated app looks up the item in the
set. It passes the query a *row view*, an `ItemView` that borrows the
row. The query can read the status and call `id()` without a second
lookup.

An action receives `tx` of type `&mut Tx<'_>`. The `Tx` borrows
Publishing's state and the current engine transaction (the *flow*).
The table compares the two headers using `items` for `tx.items()`,
the action's access to the set.

| Operation | Publishing | Local items |
| --- | --- | --- |
| Identify an item | `Item` | `ItemId` |
| Store a row | `items.set(item, ItemFields { status })` | `items.add(Item { status })` returns a new `ItemId` |
| Pass the input to `status` | `Item` | `ItemView<'_>` |

In *Local items*, the app [checks membership](reference.md#membership-checks)
before calling `status` or any of the four actions. A missing item
gives `None` for `status` and the refusal `ItemNotFound` for an
action. Even `draft(Item)` needs an existing item, so none of the
four actions can create the first one.

To let the app create items, add `create() : (Item)` under `actions`.
Its implementation can call `tx.items().add(Item { status: ItemStatus::Draft })`
and return the new `ItemId` for the app to pass to `publish`.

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
calls `kind()` on the stored field and wraps the result in `Some`.
After `archive`, the query still finds the row and returns
`Some(Status::Archived)`. The `published` query returns one
`PublishedRow` per published item, pairing its identity with its time.

The [engine's `Time`](../../engine/src/flow.rs) wraps a `u64`.
The picture follows a single item, the only one in Publishing,
published at `Time(42)`. It shows which query returns that time and
what changes when the author archives it. The `status(item)` row
gives the value inside `Some`. The `published()` row gives the list
of `PublishedRow` values.

![After draft, publish at time 42, and archive, the stored ItemFields.status is ItemStatus::Draft, ItemStatus::Published with published_at Time(42), and ItemStatus::Archived. kind() turns each into Status::Draft, Status::Published, or Status::Archived without the time, and status(item) returns it inside Some. With only this item, published() returns an empty list after draft and after archive, and after publish one PublishedRow that carries the stored Time(42).](images/status-enums.svg)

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

The generated `State` holds a table of rows for `Items`. The generator
defines one index key per stage. When `State::new` creates the table,
it gives the engine this closure. The engine passes in a row and a
recorder, `facts`. The closure calls `facts.member_of` once with the
key for the row's current stage.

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

Suppose two items are published, one at `Time(42)` and the other at
`Time(43)`. The index for `Published Items` contains both identities.
When `archive` calls `set_status` on the first item, the engine moves
its identity from the `Published Items` index to the `Archived Items`
index. The row keeps the same identity in `Items` and loses its time.

The `published` query uses `ReadTx` for read-only access to the flow
and state. Now `tx.items().published()` yields only the second
identity. The query looks up that row in `Items` to get `Time(43)`
and returns one `PublishedRow`.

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

Both instances use the Rust type `crate::posting::Posting`. Each
allocates identities in its own set of posts. In the
[Blog test](../../codegen-tests/src/blog/tests.rs), the first post in
each set has number 1. Blog encodes the two identities as
`Posting.Posts~1` and `Announcements.Posts~1`. The binding
`Item = Posting.Post` selects `Posting`.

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

Blog gives posts from `Posting` the type `PostingPostId` and posts
from `Announcements` the type `AnnouncementsPostId`. `App::publish`
takes a `PublishInput` with a session token and a `post` of type
`PostingPostId`. Rust rejects an `AnnouncementsPostId` in that field
at compile time.

For the call on line 10, the generated code passes
`crate::publishing::Item::bind(post.into())` to the action.
`post.into()` yields an `engine::Ref`, the engine's representation
of the post's identity. `Item::bind` wraps that same identity as an
`Item`. For `Posting.Posts~1`, the action looks up the row in `Items`
that `draft` stored under that identity.

### What does a refusal undo?

Suppose the author tries to publish the same post twice. The second
request only reads data on lines 7 through 9. On line 10 the action
returns `NotADraft` before it reaches `set_status`. There are no
writes to undo. The caller gets `AlreadyPublished` because of the
handler on line 11.

The engine distinguishes two scopes for rollback.

1. Before the action, the generated code saves a position in the undo
   log, a *savepoint*, with `let mark = flow.savepoint();`. On refusal
   the engine calls `flow.undo_to(mark)`. This undoes any writes by
   the action and leaves earlier writes in place for the handler.
2. Blog's handler chooses `fail AlreadyPublished`. The engine rolls
   back the whole request, including any writes before the savepoint.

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
takes a post body and publication time. Its implementation returns
`"Featured"` for every post.

```text
25 | reaction LabelPublishedPosts
26 |   after Publishing.publish(item: post) : (publishedAt)
27 |   where
28 |     each topic in Topics.categories()
29 |     details = Posting.postDetails(post)
30 |     topic.name is labelFor(details.body, at: publishedAt)
31 |   then Topics.add(topic.category, item: post)
```

The `AfterRun` enum holds the inputs for a queued reaction. When
`Publishing.publish` succeeds, the generated code queues
`AfterRun::LabelPublishedPosts { post, published_at }` in the
request's flow. If the engine rolls back the request, it discards
the queued run.

The [Blog test](../../codegen-tests/src/blog/tests.rs) publishes a
new post and runs the queued reactions in two calls. Both use `3`
as the random seed.

1. `app.publish(14, 3, PublishInput { token, post })` answers with
   a publication time of `Time(14)`. The post is public when the
   call returns. It does not yet appear under `Featured`.
2. The caller runs `app.run_after(15, 3)` to drain the queue. Each
   run gets a separate flow. The reaction runs at time 15 and passes
   the saved `Time(14)` to `labelFor`. After the call, `category_posts`
   lists the post under `Featured`.

`LabelPublishedPosts` evaluates `where` against the current data.
It skips a category if the post details are missing or the category
name differs from the result of `labelFor`. It calls `Topics.add`
once per match.

The picture follows the test's two calls, from the request at 14 to
the reaction at 15. Numbered rows are composition lines, and the
other rows are Rust. The engine rolls back the request for all four
errors shown, including `AlreadyPublished`.

![The caller runs app.publish at time 14 with a token and a post of type PostingPostId. Lines 7 to 9 of the publish request check the signed-in user, the post and its author; the engine rolls back the request for NotSignedIn, PostMissing and Forbidden. Line 10 runs as generated Rust: it binds the post to crate::publishing::Item, takes a savepoint, and calls Actions::publish. On NotADraft the engine undoes the writes since the savepoint, then line 11 rolls back the request with AlreadyPublished. On success the action stores ItemStatus::Published with published_at, the generated code queues LabelPublishedPosts with the post and the same time, and line 12 answers with it. After the commit, the caller runs app.run_after at time 15. The queued post and Time(14) enter the reaction at line 26. A missing post or a topic name that differs from labelFor skips the topic, and line 31 calls Topics.add once per match.](images/publish-request.svg)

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
The app snapshot includes [Blog's flow tree](../../../fixtures/compositions/examples/blog/flow-tree.txt).

If you change the generated text deliberately, update the snapshots.

1. Run the relevant snapshot test with `UPDATE_EXPECTED=1`.
2. Review the diff for unintended changes.
