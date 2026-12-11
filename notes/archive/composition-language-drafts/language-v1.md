# The composition language, draft v1

A draft for the advisory board. Nothing here is decided except where marked
**(decided)**.

## 1. What it is for

An application is built from concepts that never call each other. The
composition language connects them, in `.sync` files compiled to Rust:

- **reactions:** when an action succeeds in one concept, act in others;
- **requests:** what a client may ask, the checks, the actions, the answer;
- **views:** named reads over several concepts (conditions, rows, response
  shapes);
- **computations:** pure functions written in Rust, called by name.

The bar: everything the course-forum app (commons) does with the earlier
TypeScript language, functionally, written so a student new to concept design
can read it and say what happens.

**Principles.**

1. A request reads top to bottom: every exit is on the line that causes it.
2. *When* something applies is declarative; *what to do* is a list of steps.
3. A name is introduced on the line that gives it its value, once. There is
   no implicit equality: compare with `=`.
4. One way to write each thing; calls look like the `.concept` signatures.
5. The language stays small and closed (no `while`, no mutable variables, no
   recursion). Anything that needs real code is a Rust computation.

## 2. Files and forms

```text
app.sync          app Blog / concepts ...           (decided: the application file)
*.sync            reaction, request, view, computation, constant
```

Indentation is two or four spaces per level, as in `.concept` files; `--`
starts a comment. Names of reactions are `UpperCamel`; requests, views,
computations, constants, and variables are `lowerCamel`; error codes are
`UpperCamel`, like refusal codes (`Forbidden`, `NotADraft`).

The examples use this application file:

```text
app Blog

concepts
  Accounting
  Sessioning [Subject = Accounting.User]
  Posting [Author = Accounting.User]
  Commenting [Author = Accounting.User, Target = Posting.Post]
  Publishing [Item = Posting.Post]
  Reviewing [Reviewer = Accounting.User, Item = Posting.Post]
  Flagging [Reporter = Accounting.User, Target = Posting.Post or Commenting.Comment]
  Notifying [Recipient = Accounting.User, Subject = Posting.Post or Commenting.Comment]
```

## 3. Reactions

```text
reaction UnpinReviewsOfArchived
  when Publishing.archive (item)
  for each review in Reviewing.pinned (item)
  then Reviewing.unpin (review)

reaction ArchiveUpheldPosts
  when Flagging.uphold (flag)
  target = Flagging.flagDetails (flag).target
  where target is Posting.Post
  then Publishing.archive (item: target)

reaction ReplyNotifiesWatchers
  when Commenting.add (target: post, author) : (comment)
  owner = Posting.post (post).author
  for each watcher in Subscribing.subscribers (target: post)
  where watcher != author and watcher != owner
  then Notifying.notify (recipient: watcher, kind: NewComment, subject: comment)
```

A reaction has a **head** and a **body**.

- **`when`** names one action, written like its signature. It matches every
  successful call of that action, from a request or from another reaction.
  Its inputs are bound by name; outputs after the colon. Only the parts used
  are written.
- **The rest of the head is declarative.** It says when the reaction applies
  and to which rows:
  - `name = expression` binds a value. If the expression is a lookup with no
    row, the reaction does not apply.
  - `for each x in <list>` makes the body run once per row.
  - `where <condition>` keeps only the cases where it holds.
  If nothing remains, the reaction simply does not run; that is not an error.
- **`then`** starts the body: steps that run in order (section 6), once per
  case the head produced. `then` takes one step on its line, or an indented
  block.

```text
reaction PurgeClearsPost
  when Trashing.purge (item)
  then
    Formatting.clear (target: item)
    Linking.clearLinks (source: item)
    if Locking.isLocked (target: item)
      Locking.unlock (target: item)
    if exists Posting.post (item)
      Posting.delete (post: item)
```

## 4. Requests

```text
request publishPost (session, post)
  user = signedInUser (session) otherwise NotSignedIn
  check Posting.post (post).author = user otherwise Forbidden
  publishedAt = Publishing.publish (item: post)          -- NotADraft answers NotADraft
  answer (publishedAt)

request deletePost (session, post) at "/posts/delete"
  user = signedInUser (session) otherwise NotSignedIn
  existing = Posting.post (post) otherwise PostNotFound
  check not Trashing.isTrashed (item: post) otherwise NotFound
  check existing.author = user otherwise Forbidden
  node = Conversing.nodeOf (item: post) otherwise NotFound
  check no Conversing.children (node) otherwise PostHasReplies
  Posting.delete (post)
  answer (post)
```

- **Inputs** are named in the header; their types are inferred from use.
  `optional note` may be left out by the client; `limit = 20` has a default.
- **`at "/path"`** sets the HTTP path; without it the server derives one from
  the name.
- **The body is steps** (section 6). Every path ends in exactly one of:
  - `answer (fields)` or `answer <view call>`: commit, answer the fields;
  - `fail Code`: roll everything back, answer the error;
  - `answer error Code`: commit the writes so far, answer the error (for
    example, recording a failed sign-in attempt).
  The checker rejects a request with a path that ends without one.
- **The answer type** and **the error codes** a request can answer (its own,
  the refusals it lets through, and those its reactions can cause) are
  generated for clients.

## 5. Views

A view is a named read: a condition, one row, or many rows. Views read only;
they never call actions.

```text
view signedInUser (session) : optional (user)
  user = Sessioning.current (session)

view mayModerate (user)
  where Roling.has (user, capability: Moderate) or Roling.isAdmin (user)

view feed () : many
  for each post in Publishing.published ()
  p = Posting.post (post)
  order by p.createdAt descending
  select (post, author: p.author, title: p.title)

view threadStats (conversation) : one
  posts = publicPosts (conversation)
  select
    replies: count (for each p in posts where exists Conversing.parent (p.node))
    lastActivity: max (for each p in posts select p.createdAt)
    participants: distinct (for each p in posts select p.author)

view homeFeed () : many
  for each c in Conversing.byLastActivity ()
  where intact (c.item)
  summary = postSummary (c.item)
  select
    conversation: c.conversation
    category: Categorizing.home (item: c.item) otherwise none
    tags: Tagging.tags (target: c.item)
    locked: Locking.isLocked (target: c.conversation)
    post: summary
    include threadStats (c.conversation)
```

- **The header** gives the shape: no colon is a condition (true when the body
  yields a case); `: one`, `: optional`, `: many`; `: optional (user)` is
  shorthand for one optional value named `user`.
- **The body** is declarative, like a reaction's head: bindings, `for each`,
  `where`, then `order by` and `select`. A binding whose lookup has no row
  drops the case; `otherwise none` keeps it with the field absent.
- **`select`** lists the fields of each row: `name: expression`, or a bare
  name. A field may be a list (a many query or view), a nested row, or
  `include view (...)`, which adds that view's fields to this row.
- **Lists and aggregates:** `(for each x in <list> where <c> select <e>)` is a
  list; `count`, `sum`, `min`, `max`, `distinct`, and `first` take a list.

## 6. Steps (request bodies and reaction bodies)

| Step | Meaning |
| --- | --- |
| `Concept.action (args)` | call an action; its reactions run before the next step |
| `name = expression` | bind a value; for an action, its output (one output: the value; several: a row) |
| `name = lookup otherwise Code` | a lookup that may find nothing; in a request, `Code` fails it |
| `name = lookup otherwise none` | the value may be absent; using it where a value is required is a type error |
| `check condition otherwise Code` | in a request: fail with `Code` unless the condition holds |
| `if c` / `else if c` / `else` | blocks |
| `for each x in <list> [where c]` | a block run once per row |
| `answer ...`, `fail Code`, `answer error Code` | request endings (section 4) |

**Refusals.** Every action declares its refusal codes.

- In a request, a refusal fails the request with its own code by default (all
  writes roll back). Under the call, `on NotADraft: fail AlreadyLive` maps it;
  `on NotADraft: ignore` carries on as if the call had not happened (only that
  call's writes are undone).
- In a reaction, a refusal fails the whole flow by default, and the request
  that started it answers that code. `on Code: ignore` and `on Code: fail
  Code2` work as in requests. The build warns about refusals a reaction leaves
  unhandled, listing the requests they can reach.

## 7. Expressions and conditions

- Names, fields (`p.author`), literals (`"text"`, `3`, `true`), lists
  (`[Grade, Roster]`), classification values (`Draft`, resolved by the
  expected type), constants, and `now` (one instant per flow).
- Calls: concept queries, views, and computations, all as
  `Name.query (args)` or `view (args)`; `.field` selects from a one-row
  result. A many-row query is a list.
- Arguments are by name: `(item: post)`; a bare name passes the variable of
  that name to the part of that name.
- Comparisons `=`, `!=`, `<`, `<=`, `>`, `>=` (the build checks the value type
  can be ordered); `and`, `or`, `not`; `x in <list>`; `exists <lookup>`,
  `no <lookup>`; `x is Concept.Type` narrows a parameter filled by several
  types (decided: the application file).

## 8. Computations and constants

```text
computation taskListKey (members: set of Accounting.User) : (key: Name)

constant staffCapabilities = [Grade, ManageRoster, Moderate]
```

A computation is declared with its signature and written in Rust: the build
generates a `Computations` trait, and the app implements it. Computations are
pure: no state, no actions. Constants are literals or lists of literals.

## 9. How a flow runs

- A request starts one flow, one transaction.
- When an action succeeds, its reactions run at once, depth first, in a fixed
  order (the order of their files, then of their declarations), before the
  caller's next step. Each reaction's head reads the state as it is then.
- The build knows statically what every action can set off. A reaction cycle
  is an error. For every request, the build writes its **flow tree**: every
  reaction and action it can set off, and every error it can answer.
- The build warns when two reactions on the same action write to the same
  concept (their order would matter).
- A fault (a bug) is never handled: the flow rolls back and the client gets an
  internal error with a trace id (decided: faults never reach concept code).
- Answers are sent after commit.

## 10. What the earlier language had that this one drops

- A name written twice meaning "equal" (unification): write `=`.
- A request as sibling rules with labels and opposite conditions.
- Visible request plumbing (request IDs, step rules, `earlier` for
  correlation).
- Reactions to faults.
- Triggers before an action runs, on refusals, on any action's outcome, and
  after a flow settles: none is used by commons; they can be added later.

## 11. Questions for the board

1. Is the split right: declarative reaction heads and views; steps in
   requests and reaction bodies? Is `then` worth its keyword?
2. Refusals: requests let a refusal through by default; reactions fail the
   flow by default with a build warning. Right defaults?
3. `fail` (roll back) and `answer error` (keep writes): needed, and named
   well?
4. The guard commons runs before every request with a session (end an expired
   session, answer `Unauthorized`): this draft has no form for it. Requests
   call `signedInUser`, and an expired session reads as none; ending stale
   sessions moves to Sessioning or a timer. Acceptable?
5. Views cover both conditions and response shapes (commons had `view` and
   `former`). One form, or two?
6. Anything commons does that this draft cannot express, and anything that
   reads worse than it should.
