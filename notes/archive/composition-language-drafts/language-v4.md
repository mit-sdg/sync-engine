# The composition language, draft v4

A draft for the advisory board. Nothing here is decided except where marked
**(decided)**. Each version was tested by rewriting 32 commons compositions in
it (`language-v3-examples.md` is the latest set; v4 changes only rules, not
how the examples read); section 12 lists what changed.

## 1. What it is for

An application is built from concepts that never call each other. The
composition language connects them, in `.sync` files compiled to Rust
**(decided)**:

- **reactions:** when an action succeeds in one concept, act in others;
- **requests:** what a client may ask, the checks, the actions, the answer;
- **views:** named reads over several concepts: conditions, rows, response
  shapes;
- **computations:** pure functions written in Rust, called by name.

The bar: everything the course-forum app (commons) does with the earlier
TypeScript language, functionally, written so a student new to concept design
can read it and say what happens.

**Principles.**

1. A request reads top to bottom: every exit is on the line that causes it.
2. *When* something applies is declarative; *what to do* is a list of steps.
3. A name is introduced once, on the line that gives it its value. There is no
   implicit equality: compare with `=`.
4. One way to write each thing; calls and view headers look like the
   `.concept` signatures.
5. The language stays small and closed: no `while`, no mutable variables, no
   recursion. Anything that needs real code is a Rust computation.

## 2. Files, names, and lines

```text
app.sync          app Blog / concepts ...           (decided: the application file)
*.sync            reaction, request, view, computation, constant
```

- Indentation is two or four spaces per level, as in `.concept` files; `--`
  starts a comment. A line continues while a parenthesis or bracket is open,
  and onto a next line that starts with `and` or `or` (its indentation is
  free).
- Reaction names are `UpperCamel`; requests, views, computations, constants,
  and variables are `lowerCamel` and share one namespace: a name cannot be
  bound twice in one body. The variable of a `for each` inside a list or a
  nested field is local to it. Error codes are `UpperCamel`, like refusal codes
  (`Forbidden`, `NotADraft`).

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
  Subscribing [Subscriber = Accounting.User, Target = Posting.Post]
  Flagging [Reporter = Accounting.User, Target = Posting.Post or Commenting.Comment]
  Notifying [Recipient = Accounting.User, Subject = Posting.Post or Commenting.Comment]
  Mailing [Recipient = Accounting.User]
```

## 3. Values, lookups, and absence

- **A call** to a concept query, a view, or a computation is written like a
  signature: `Posting.post (post)`, `signedInUser (session)`. Arguments are by
  name (`(item: post)`); a bare name passes the variable of that name to the
  part of that name.
- **Results.** A one-column result is the value; a several-column result is a
  row (`p.author`), which may also be taken apart:
  `(conversation, node) = Conversing.start (item: post, at: now)`. A many-row
  query or view is a list. The same holds for an action's outputs
  (`Inviting.verify (code).address`).
- **A lookup** is a call whose result may be missing: an `optional` query or
  view, or a field reached through one. What happens when it finds nothing
  depends on where it stands:
  - bound in a reaction head or a view body: the case is left out;
  - bound in a step: the line says (`otherwise Code` in a request,
    `otherwise none` anywhere, or `if name = ...`);
  - anywhere else (a condition, an answer field, a view field): it is an
    absent value, and the rules below decide;
  - as an argument to a call: not allowed; bind it first.
- **Absent values.** `otherwise none` keeps an **absent** value; an optional
  column (a field that may be empty) is one too. A field of an absent row is
  absent. An absent value may be answered (the client sees `null`, typed
  `T | null`), passed to an optional part, or tested with `exists x` /
  `no x`. In a comparison it equals nothing: `=`, `<`, `>`, and `in` are
  false, `!=` is true. A condition whose whole value is absent
  (`if Locking.isLocked (target: item)` with nothing found) is false. So
  `check Posting.post (post).author = user otherwise Forbidden` also answers
  `Forbidden` when there is no post. Passing an absent value where a value is
  required is a type error.
- **Other expressions:** literals (`"text"`, `3`, `true`), lists
  (`[Grade, Roster]`), classification values (`Draft`, resolved by the
  expected type), constants, `now` (one instant per flow); comparisons `=`,
  `!=`, `<`, `<=`, `>`, `>=` (the build checks the type can be ordered);
  `and`, `or`, `not`, parentheses; `x in <list>`; `exists <lookup>`,
  `no <lookup>`; `x is Concept.Type` narrows a parameter filled by several
  types **(decided: the application file)**.
- **Lists:** `(for each x in <list> where <condition> select <expression>)`
  is a list; `count`, `sum`, `min`, `max`, `distinct`, `first` take a list;
  `min`, `max`, and `first` of an empty list are absent. Without `order by`,
  rows keep the order of the list they come from.

## 4. Reactions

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

reaction PurgeClearsPost
  when Trashing.purge (item)
  then
    Formatting.clear (target: item)
    Linking.clearLinks (source: item)
    if Locking.isLocked (target: item)
      Locking.unlock (target: item)
    if post = Posting.post (item)
      Posting.delete (post: item)
    else if node = Conversing.nodeOf (item)
      Conversing.remove (node)
```

**The head** says when the reaction applies and to which cases. It is
declarative: each line sees the names above it, and order matters only for
that.

- `when` names one action, written like its signature, and matches every
  successful call of it (from a request or from another reaction). Inputs are
  bound by name; outputs after the colon; `part: name` renames, as in
  arguments; only the parts used are written; `()` uses none. Several triggers
  that bind the same names may share one body:
  `when Accounting.register (user) or Accounting.signIn (user)`.
- `name = <lookup>`: if it finds nothing, the reaction does not apply (for
  this case).
- `for each x in <list>`: the body runs once per row.
- `where <condition>`: keeps the cases where it holds; several `where` lines
  all must hold.

If no case remains, the reaction does not run; that is not an error.

**The body** starts at `then`: one step on its line, or an indented block of
steps (section 6), run once per case.

**After commit.** A reaction written with `after` instead of `when` runs in
its own flow once the triggering flow has committed, so its failure cannot
undo what triggered it. Its head reads the committed state, `now` is its own
flow's instant, and it runs once per triggering call. If it fails, the
failure is logged with a trace id and not retried (retrying, for example
delivering mail, belongs to the concept doing it). This is for work such as
queuing an email:

```text
reaction NotificationQueuesEmail
  after Notifying.notify (recipient, kind, subject) : (notification)
  address = Accounting.email (user: recipient)
  then Mailing.enqueue (to: address, text: notificationMail (kind, subject), key: notification)
```

## 5. Requests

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
- **`at "/path"`** sets the HTTP path; without it, the request's name.
- **The body is steps** (section 6). A lookup in a request says what happens
  when it finds nothing: `otherwise Code` (fail with it) or `otherwise none`.
  Every path ends in exactly one of:
  - `answer (fields)` (bare names or `name: expression`) or
    `answer <view call>`: commit, answer;
  - `fail Code`: roll everything back, answer the error;
  - `answer error Code`: commit the writes so far, answer the error (for
    example, recording a failed sign-in attempt).
  The checker rejects a request with a path that ends without one.
- **The answer type** and **every error code** the request can answer (its
  own, the refusals it lets through, and those its reactions can cause) are
  generated for clients.

## 6. Steps (request bodies and reaction bodies)

| Step | Meaning |
| --- | --- |
| `Concept.action (args)` | call an action; its `when` reactions run before the next step |
| `name = expression` | bind a value (for an action: its output or output row) |
| `name = <lookup> otherwise Code` | request only: fail with `Code` if nothing is found |
| `name = <lookup> otherwise none` | keep an absent value (section 3) |
| `check condition otherwise Code` | request only: fail with `Code` unless it holds |
| `if condition` / `else if` / `else` | blocks |
| `if name = <lookup> [where condition]` | a block that runs when the lookup finds something (and the condition holds), with `name` bound inside it |
| `for each x in <list> [where condition]` | a block run once per row |
| `answer ...`, `fail Code`, `answer error Code` | request endings (section 5) |

In a reaction body, a lookup is used only through `if name = ...`,
`otherwise none`, or `exists`; the head is the place to say "only when this is
found".

**Refusals.** Every action declares its refusal codes.

- In a request, a refusal fails the request with its own code by default
  (everything rolls back).
- In a reaction, a refusal fails the whole flow by default, and the request
  that started it answers that code.
- Under a call, `on Code: <step>` handles one refusal: `ignore` carries on as
  if the call had not happened (only that call's writes are undone); `fail
  Code2` and, in a request, `answer error Code2` end differently.
- The build does not warn about unhandled refusals; each request's flow tree
  (section 9) lists every code it can answer and where it comes from.

## 7. Views

A view is a named read, with a header like a concept query's signature. Views
never call actions.

```text
view signedInUser (session) : optional (user)
  user = Sessioning.current (session)

view mayModerate (user)
  where Roling.has (user, capability: Moderate) or Roling.isAdmin (user)

view feed () : many (post, author, title)
  for each post in Publishing.published ()
  p = Posting.post (post)
  include p                              -- binds author and title from p
  order by p.createdAt descending

view threadStats (conversation) : (replies, lastActivity, participants)
  posts = publicPosts (conversation)
  replies = count (for each p in posts where exists Conversing.parent (p.node))
  lastActivity = max (for each p in posts select p.createdAt)
  participants = distinct (for each p in posts select p.author)

view homeFeed () : many (conversation, category, tags, locked, post, replies,
                         lastActivity, participants)
  for each c in Conversing.byLastActivity ()
  where intact (c.item)
  conversation = c.conversation
  post = postSummary (c.item)                         -- no summary: the row is left out
  category = Categorizing.home (item: c.item) otherwise none
  tags = Tagging.tags (target: c.item)
  locked = Locking.isLocked (target: c.conversation)
  include threadStats (conversation)
  order by c.lastActivity descending

view gradebook (course) : many (student, cells)
  for each student in Rostering.students (course)
  order by student.name
  cells : many (item, score, status)
    for each item in Grading.items (course)
    g = Grading.grade (student, item) otherwise none
    include g                                         -- score and status, absent if no grade
```

- **The header** is a signature: no colon is a condition (true when the body
  yields a case); `: (fields)` exactly one row; `: optional (fields)`;
  `: many (fields)`. A `: (fields)` view that yields no row is a fault.
- **The body** is declarative, like a reaction's head: bindings, `for each`,
  `where`, and `order by` (ascending unless `descending`). It must bind every
  field the header names (an input of the same name counts).
  `include <row or view call>` binds those header fields that the body does
  not bind itself, from that row; its other fields stay reachable through the
  row's name. `include c (conversation, root)` names the fields it fills. A
  header field that two `include`s could fill is an error unless one of them
  names it or the body binds it. A `for each` variable named like a header
  field binds it. Everything bound inside a nested field is local to it. A binding whose lookup finds nothing leaves the case out;
  `otherwise none` keeps it with the field absent, and `include` of an absent
  row makes its fields absent.
- **A nested list** is a field declared like a small view, `cells : many
  (item, score, status)`, with an indented body of the same kind.

## 8. Computations and constants

```text
computation notificationMail (kind, subject) : (text: MailText)
computation taskListKey (members: set of Accounting.User) : (key: Name)

constant staffCapabilities = [Grade, ManageRoster, Moderate]
```

A computation is declared with its signature and written in Rust: the build
generates a `Computations` trait that the app implements. Computations are
pure: no state, no actions, never missing. Constants are literals or lists of
literals.

## 9. How a flow runs

- A request starts one flow, one transaction.
- When an action succeeds, its `when` reactions run at once, before the
  caller's next step. **All their heads are read first,** against the state
  right after the action; then their bodies run, one reaction after another,
  depth first. So a reaction's head never sees what a sibling did: "when a
  post is purged, find its conversation" finds it even if a sibling deletes
  the post.
- Bodies run in the order of the reactions' names. The order is not meant to
  matter, and the build warns where it could:
  - a reaction's body reads (a lookup in a step) a concept that a sibling, or
    what the sibling sets off, writes;
  - a reaction's head reads a concept that a sibling writes, and its body
    acts on that concept (its facts may be stale when its body runs).
  Sibling reactions that only write (three reactions adding notifications for
  three audiences) do not warn. The flow tree shows, for each action, its
  reactions and the concepts each writes, and reports the same action called
  with the same inputs on two paths as duplicate work.
- Within a body, steps run in order. The build warns when a step reads a
  concept written by the reactions an earlier step on the same path set off
  (for example, looking up a post's node after deleting the post); a step's
  own call does not count, since it is in plain sight.
- "Sibling" means every reaction on the same action, in any file. `after`
  reactions are not siblings of `when` reactions.
- `after` reactions run once the flow commits, each in its own flow, in name
  order; each sees what earlier ones committed, and its own actions set off
  reactions as in any flow.
- The build knows statically what every action can set off. A cycle of `when`
  reactions is an error. For every request, the build writes its **flow
  tree**: each reaction and action it can set off, and each error code it can
  answer.
- A fault (a bug) is never handled: the flow rolls back and the client gets an
  internal error with a trace id **(decided)**. Answers are sent after
  commit.

## 10. What the earlier language had that this one drops

- A name written twice meaning "equal" (unification): write `=`.
- A request as sibling rules with labels and opposite conditions.
- Visible request plumbing (request IDs, step rules, `earlier`).
- Reactions to faults.
- Triggers before an action runs, on refusals, on any action's outcome, and
  after a flow settles: none is used by commons; they can be added later.
- The guard that ran before every request with a session and ended expired
  sessions: requests call `signedInUser`; an expired session reads as none;
  ending stale sessions is Sessioning's job or a timer's (the outside-world
  piece).

## 11. Questions for the board

1. Is the split right: declarative reaction heads and views; steps in
   requests and reaction bodies? And the order rule: sibling heads read
   first, bodies in name order, with build warnings where order could
   matter?
2. Refusal defaults: let through in requests; fail the flow in reactions;
   listed in flow trees rather than warned about.
3. `fail` (roll back) versus `answer error` (keep writes): needed, and named
   well?
4. `after` reactions for work that must not undo its trigger: right, and
   enough for the outside-world piece to build on?
5. One `view` form for conditions, rows, and response shapes, with a
   signature header.
6. Anything commons does that v2 cannot express; anything that reads worse
   than it should.

## 12. Changes from v3

- One rule for a lookup that finds nothing outside a binding: it is an absent
  value, and the comparison rules decide (`!=` is true).
- Warnings: no warning for siblings that only write; warnings for a body that
  reads what a sibling writes, and for a head whose facts a sibling may make
  stale; step-order warnings follow paths and skip a step's own call;
  duplicate work is reported in the flow tree.
- `include x (fields)`; two `include`s competing for a field is an error.
- Settled: `for each` variables bind header fields; nested fields keep their
  names local; lookups in answer and view fields are absent values; `after`
  flows see earlier commits and set off reactions.

## Changes from v2 to v3

- **Order:** all sibling heads are read right after the action, before any
  sibling body runs; the build warns about read/write overlaps between
  siblings and between steps (R8, R11).
- **Lookups and absence:** where a lookup may stand and what "nothing" means
  there; a lookup in a condition makes it false; fields of an absent row are
  absent; comparisons with an absent value (F1, F3, R13, R16).
- **Views:** `include` fills only the header fields not bound otherwise;
  nested lists are declared like small views (`cells : many (...)`) instead
  of ending in `select` (F1, F2).
- `if name = <lookup> where <condition>`; lines continue on `and` / `or`.
- `after` reactions: what they read, `now`, failure (logged, not retried).
- `min`, `max`, `first` of an empty list are absent; rows keep their list's
  order without `order by`; local variables in lists and nested fields.

## Changes from v1 to v2

- `if name = <lookup>` blocks, so a branch can depend on a found value (R8 and
  R9 are one reaction again).
- `after` reactions (work that must not undo its trigger, R6).
- `when A or B` for one body with two triggers (R3, R7).
- Views: a signature header (fields named once), `include` for a row,
  nested-list blocks with `order by` and bindings (F1, F2, Q5); taking apart a
  row (Q3).
- Absent values: what they allow, and `null` on the wire (Q10).
- Line continuation inside brackets.
- No build warnings for unhandled refusals; flow trees list them.
- Sibling reactions run in name order (stable under file moves).
- Settled readings: one-column results are values; `()` uses no inputs; no
  literals in `when` (use `where`); head lines in order, `where` lines joined
  by `and`; `order by` ascending by default.
