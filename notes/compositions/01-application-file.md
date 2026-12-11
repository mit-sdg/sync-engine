# The application file

A concept names the identities it needs from outside as parameters.
The application fills those parameters with identity types from its
concept instances. Publishing can work with an `Item` without referring to
Posting in its own specification or implementation.

## An example

```text
app Blog

concepts
  Accounting
  Posting [Author = Accounting.User]
  Publishing [Item = Posting.Post]
  Flagging [Reporter = Accounting.User, Target = Posting.Post or Announcements.Post]
  Sessioning [Subject = Accounting.User]
  Categorizing as Topics [Item = Posting.Post]
  Posting as Announcements [Author = Accounting.User]
```

## What the author writes

The application header and concept list live in one file, such as
`Blog.app`. Write the `app` header and `concepts` heading at the left margin.
Indent the concept lines by one level of two or four spaces. A separate
file lets tools read the concept instances and their bindings without
reading compositions. Compositions refer to instances by
the names in this list, as in `Topics.add`. See
[the composition language](02-language.md).

Each line names a concept and fills each parameter once in brackets.
`as` gives the instance a distinct name. Each instance has its own state.
A binding takes one identity type owned by an instance in the app, or a
closed list of such types joined by `or`. Bindings may refer to instances
anywhere in the list.

One Flagging instance can apply the same moderation rules to posts and
announcements. Separate Flagging instances give each its own queue and rules.
An explicit list keeps the accepted kinds fixed as the app gains concepts.
An identifier from a sign-in service is a value. A concept can map that
value to an identity in a set it owns. See
[Identities](../ssf/reference.md#identities).

## What the engine does

The `app` crate checks the concept names, unique instance names, parameter
bindings, and ownership of the named types. Code generation builds one Rust
`App` with state for each instance and conversions for the bound identities.
A post can be passed where Publishing expects an item. An unrelated user
identity fails the type check.

A parameter filled by several types still carries one identity. Its origin
identifies the instance and set that issued it. A composition can narrow it
with `target is a Posting.Post`. Request decoding checks the allowed
origin. Membership is checked separately. The wire spells an identity as
`Instance.Set~number`, including when the type allows more than one origin.

Persistence also names origins by instance and set. Reordering the list
preserves those names. Renaming an origin requires a stored name mapping.
Changing the allowed kinds of a parameter is a schema change. See
[Persistence](../engine/08-persistence.md) and
[Migrations](../engine/12-migrations.md).
