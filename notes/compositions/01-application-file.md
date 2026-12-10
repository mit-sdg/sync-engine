# The application file

**Decided with the lead designer on 2026-12-07,** after an advisor round on
filling parameters (`../advisors/18-filling-parameters/`: Opus 5.5, GPT-6.2
Astra, Gemini 4 Neon, unanimous).

Concepts never refer to each other. When a concept needs something from
outside, it takes it as a parameter (`concept Publishing [Item]`: "I publish
items, and I do not care what they are"). An application says what each
parameter is, in one file.

## An example

```text
app Blog

concepts
  Accounting
  Posting [Author = Accounting.User]
  Commenting [Author = Accounting.User, Target = Posting.Post]
  Publishing [Item = Posting.Post]
  Flagging [Reporter = Accounting.User, Target = Posting.Post or Commenting.Comment]
  Sessioning [Subject = Accounting.User]
  Categorizing as Topics [Item = Posting.Post]
```

## What the author writes

- **One application file,** `Blog.app` (decided 2026-12-07: `.app`, read by
  its own `app` crate, so an app can be read without its compositions), with
  the `concepts` list. Reactions, requests, and views go in `.composition`
  files, grouped by topic; they refer to concepts by the names this file gives
  (`Publishing.archive`, `Topics.add`).
- **Each line uses one concept,** in the bracket form of the concept's own
  header with the parameters filled in: `concept Publishing [Item]` becomes
  `Publishing [Item = Posting.Post]`. `app Blog` mirrors `concept Publishing`.
- **`as` uses a concept again** under another name, with its own state:
  `Categorizing as Topics`.
- **Every parameter is filled,** by a type that a concept in the app owns
  (`Posting.Post`: the members of a set Posting owns), or by a closed list of
  such types joined by `or`. One Flagging with `Target = Posting.Post or
  Commenting.Comment` is one moderation queue over posts and comments, with
  one rule ("one open flag per reporter and target") across both. Separate
  instances (`Flagging as PostFlags`, `Flagging as CommentFlags`) are for
  when the app wants independent copies, each with its own queue and rules.
- **No unbound parameters.** "Any identity" would let a post be passed as a
  session's subject and would grow silently as concepts are added; outside
  identifiers are values, not identities ([../ssf/reference.md](../ssf/reference.md), "Identities");
  and identities are never chosen by a caller. Users from an outside sign-in
  service come from a concept that owns users and maps each outside ID to a
  user; a small stock concept can provide this (for example `Identifying`,
  with `identify (OutsideId) : (User)`).
- **No shared registration concept** just to express "post or comment": it
  would have no behavior of its own, and every new post or comment would
  need a reaction to register it.

## What the engine does

- **The `app` crate** reads and checks the `.app` file, as `concept` does for
  `.concept` files: every concept exists, every parameter is filled exactly
  once, every binding names a type that a concept in the app owns.
- **Compiled, not interpreted.** Code generation turns the application into
  Rust: one `App` holding every concept's state, and the conversions between
  bound identity types, so a post can be passed where Publishing expects an
  item and passing a user there does not compile. Changing a composition
  needs a rebuild.
- **Concept code does not change.** `flagging::Target` stays one 16-byte
  identity; the concept never learns that the app passes it two kinds. An
  identity already records which concept instance and set created it, so a
  list costs nothing at run time. The generated app code turns a `Target`
  back into "a post" or "a comment" by its origin (an enum for dispatch,
  never stored); an identity outside the list is a fault.

## Decided with later pieces

- **Reactions** (piece 2): how a reaction narrows a listed parameter back to
  one kind (an exhaustive `case`, a type on the binding, or `target is
  Posting.Post`), with a warning when a kind in the list is never handled.
- **Requests** (piece 3): an identity sent by a client has its kind checked
  when the request arrives; a wrong kind is the client's mistake, not a
  fault. Membership is a separate check.
- **The wire:** listed identities travel with their kind
  (`{"kind": "Posting.Post", "id": "…"}`).
- **Persistence:** stored identities record their origin by stable names
  (`Topics.Categories`), so reordering or renaming the application file does
  not change what saved data means. Removing a kind from a list requires
  checking or migrating stored references of that kind.
