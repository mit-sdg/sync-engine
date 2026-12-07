# The composition language, draft v9

A draft for the advisory board. Nothing here is decided except where marked
**(decided)**. Each version was tested by rewriting 32 commons compositions in
it; v5 revised v4 after the board's first review
(`../../advisors/20-composition-language/1-responses.md`); v6 and v7 revise
it after rewriting the examples (`language-v6-examples.md` is the latest
set: every request answers as in commons); v8 revises v7 after the board's
second review, and v9 after its third; section 12 lists what changed.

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
2. *When* something applies is declarative ("the head decides, looking at the
   state right after the action"); *what to do* is a list of steps.
3. A name is introduced once, on the line that gives it its value. There is no
   implicit equality.
4. A missing value never makes a condition true by accident.
5. One way to write each thing; calls and view headers look like the
   `.concept` signatures.
6. The language stays small and closed: no `while`, no mutable variables, no
   recursion. Anything that needs real code is a Rust computation.

## 2. Files, names, and lines

```text
app.sync          app Blog / concepts ...           (decided: the application file)
*.sync            reaction, request, view, computation, constant
```

- Indentation is two or four spaces per level, as in `.concept` files; `--`
  starts a comment. A line continues while a parenthesis or bracket is open,
  and onto a next line that starts with `and`, `or`, `otherwise`, or `on`
  (its indentation is free).
- Reaction names are `UpperCamel`; requests, views, computations, constants,
  and variables are `lowerCamel` and share one namespace: a name cannot be
  bound twice in one body. Names bound inside a `for each` block, a list, or a
  nested field are local to it. Error codes are `UpperCamel`, like refusal
  codes (`Forbidden`, `NotADraft`).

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

## 3. Values, lookups, and missing values

**Calls.** A call to a concept query, a view, or a computation is written
like a signature: `Posting.post (post)`, `signedInUser (session)`. Arguments
are by part name, as the `.concept` signatures name parts (a part's name is
its type's name unless written, **decided**): `(item: post)`. A bare name, or
a field `c.item`, passes to the part of the same name.

**Results.** In an expression, a one-column result is the value and a
several-column result is a row (`p.author`), which may also be taken apart:
`(conversation, node) = Conversing.start (item: post, at: now)`. A many-row
query or view is a list. The same holds for an action's outputs
(`Inviting.verify (code).address`). Adding a column to a query changes these
uses; the type checker points to each. On the wire, shapes keep their names:
a view field declared `present : many (user)` answers `[{"user": …}]`; a
field bound to a several-column query answers rows named by its columns; a
field bound to a one-column query answers bare values.

**Lookups.** A lookup is a call whose result may be missing (an `optional`
query or view, or a field reached through one), or an optional column. What
happens when it finds nothing depends on where it stands:

- bound in a reaction head or a view body: the case is left out;
- bound in a step: the line says (`otherwise Code` in a request,
  `otherwise none`, or `if let name = ...`);
- anywhere else (a condition, an answer field): it is a missing value;
- as an argument to a call: not allowed unless the part is optional; bind it
  first. (A call that is never missing, such as a computation or a `: (…)`
  query, may be an argument; a `: (…)` query can still answer
  `<Type>NotFound` in a request, below.)

**Missing values.** `otherwise none` keeps a missing value, and `none` writes
one (`Tasking.create (title, assignee: none)`). A field of a missing row is
missing. A value that may be missing:

- may be answered (the client sees `null`, typed `T | null`), passed to an
  optional part, or tested with `exists x` / `no x`;
- in `=`, `in`, or used as a condition, makes it false (a missing value equals
  nothing, not even another missing value);
- may not be used with `!=`, `<`, `<=`, `>`, `>=`, or `not`: those would turn
  "missing" into "true", so the build asks the author to say what missing
  means. A comparison with a maybe-missing operand counts as maybe-missing
  itself, so `not (Posting.post (post).author = user)` needs the same care:

  ```text
  where no owner or watcher != owner
  ```

  or to bind it in the head, where a missing value leaves the case out.

**Other expressions:** literals (`"text"`, `3`, `true`, `none`), lists
(`[Grade, Roster]`), classification values (`Draft`, resolved by the expected
type), constants, `now` (one instant per flow); `and`, `or`, `not`,
parentheses; `x in <list>`; `x in Concept.Set` tests whether an identity is
a member of a top-level set that concept owns (`seat in Rostering.Seats`),
with no query needed; `x` must have that set's member type (narrow a listed
parameter with `is` first), and so a concept's set names are part of what
compositions depend on; `exists <lookup or list>` and `no <lookup or list>` (a present
`false` exists; an empty list has none); `x is Concept.Type` narrows a
parameter filled by several types **(decided)**. A comparison with a
maybe-missing operand restricts only `!=`, ordering, and `not` (section
above); `=`, `in`, `and`, and `or` stay as they are. `and` and `or` narrow
from left to right: in `no owner or watcher != owner`, the right side runs
only when `owner` is present, so `!=` is allowed there; the same holds for
`exists x and x > 3`.

**Lists.** `(for each x in <list> where <condition> select <expression>)` is
a list (without `select`, the elements themselves); `count`, `sum`, `min`,
`max`, `distinct`, `first` take a list. `min`, `max`, and `first` of an empty
list are missing; `distinct` keeps first occurrences. Rows keep the order of
the list they come from unless sorted.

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
    if let post = Posting.post (item)
      Posting.delete (post)
    else if let node = Conversing.nodeOf (item) where no Conversing.children (node)
      Conversing.remove (node)
```

**The head** decides whether the reaction applies and to which cases,
looking at the state right after the triggering action. It is declarative:
each line sees the names above it.

- `when` names one action, written like its signature, and matches every
  successful call of it (from a request or from another reaction). Inputs are
  bound by name; outputs after the colon; `part: name` renames, as in
  arguments; only the parts used are written; `()` uses none. Several triggers
  that bind the same names, with the same types, may share one body:
  `when Accounting.register (user) or Accounting.signIn (user)`.
- `name = <lookup>`: if it finds nothing, the case is left out.
- `for each x in <list>`: one case per row.
- `where <condition>`: keeps the cases where it holds; several `where` lines
  all must hold.

If no case remains, the reaction does not run; that is not an error.

`when started` is a trigger for the startup flow, which runs on every start
before any request, after the concepts' starting values are set: an
application uses it to create what must exist from the beginning
(`when started` / `then Hosting.ensureForum ()`). It cannot share a body with
other triggers, several run in name order like any siblings, and `after
started` does not exist. A fault in the startup flow stops the application
from starting. A query with no inputs gives a short name through a view
(`view theForum () : (forum)` / `forum = Hosting.forum ()`).

**The body** starts at `then`: one step on its line, or an indented block of
steps (section 6), run once per case.

**After commit.** A reaction written with `after` instead of `when` runs in
its own flow once the triggering flow has committed, so its failure cannot
undo what triggered it:

```text
reaction NotificationQueuesEmail
  after Notifying.notify (recipient, kind, subject, at) : (notification)
  address = Accounting.email (user: recipient)
  then Mailing.enqueue (to: address, text: notificationMail (kind, subject), key: notification, at)
```

- **Delivery:** each pending `after` run is recorded in the triggering commit.
  Its own flow ends it in one of two final states: **done** (its writes commit
  with the mark) or **failed**, with a trace id (its writes are discarded and
  the failure is committed). So its writes take effect at most once; after a
  crash, a run whose outcome never committed runs again, and a failed run is
  never retried and never blocks the next. Outside effects (sending the mail)
  belong to a concept that performs them after its own commit (the
  outside-world piece).
- Its head reads the committed state; `now` is its own flow's instant (pass
  the trigger's time explicitly, as `at` above). It runs once per triggering
  call; several run in the order of their triggering calls, then of their
  names; each is independent of the others' failures. If one fails, the
  failure is logged with a trace id and not retried; it never reaches the
  original request's answer.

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

request recentPosts (session, size: Count = 20)
  user = signedInUser (session) otherwise NotSignedIn
  answer feedFor (user, size)
```

- **Inputs** are named in the header. A type is inferred from use or written
  (`size: Count`); an input whose type cannot be found is an error.
  `optional note` may be left out by the client; `size: Count = 20` has a
  default. An identity input is checked for its **kind** when the request is
  decoded (a user's identity sent where a post is expected is rejected), not
  for membership; a malformed or wrong-kind identity answers `BadInput` (a
  client bug). Identities are sequential on the wire, so a client can guess
  them: no permission may depend on an identity being unguessable.
- **Members, checked at the call** (refines the decided boundary check). An
  action that takes a member of one of **its own concept's sets** refuses with
  a generated `<Type>NotFound` (`PostNotFound`, `SeatNotFound`) when that
  identity is not a member; concept code never sees a non-member. Like any
  refusal, it is let through in a request, after the checks written above the
  call, and is a fault in a reaction unless handled; `on PostNotFound: fail
  Forbidden` hides existence where needed. A **query** given a non-member of
  its own concept's sets: an `optional` or `many` query finds nothing; a
  `: (…)` query, which promises a row, fails the request with
  `<Type>NotFound` at that line (in its steps and the views they call), so
  checks written above the line still come first; in a reaction (head or
  body, and the views it calls) it is a fault, since the head saw a member
  right after its trigger. A view takes its caller's context. A **parameter** (an identity from another concept,
  such as Bookmarking's `Target`) is checked for kind only, never for
  membership, so cleaning up after a deleted post works. Concepts do not
  declare their own "not found" refusals for their own identities; a request
  that wants the answer at a point of its choosing writes `check seat in
  Rostering.Seats otherwise SeatNotFound` or a lookup with `otherwise`.
  Sessions are token values, not identities: an unknown or expired token reads
  as none in `signedInUser (session) otherwise NotSignedIn`. A token is a
  credential, so it comes from a secure random source (an engine call
  separate from the replayable `random`), not from `tx.random()`.
- **`at "/path"`** sets the HTTP path; without it, the request's name.
- **The body is steps** (section 6). Every path ends in exactly one of:
  - `answer (fields)` (bare names or `name: expression`) or
    `answer <view call>` (the view's shape, field names kept): commit,
    answer. All answers of one request have one type.
  - `fail Code`: roll everything back, answer the error;
  - `commit error Code`: keep the writes so far, answer the error (for
    example, ending an expired session and answering `Unauthorized`).
  The checker rejects a request with a path that ends without one.
- **Generated for clients:** the answer type, and every error code the request
  can answer (its own, and the refusals it lets through), with where each
  comes from.

## 6. Steps (request bodies and reaction bodies)

| Step | Meaning |
| --- | --- |
| `Concept.action (args)` | call an action; its `when` reactions run before the next step |
| `name = expression` | bind a value (for an action: its output or output row) |
| `name = <lookup> otherwise Code` | request only: fail with `Code` if nothing is found |
| `name = <lookup> otherwise none` | keep a possibly missing value |
| `check condition otherwise Code` | request only: fail with `Code` unless it holds |
| `if condition` / `else if` / `else` | blocks |
| `if let name = <lookup> [where condition]` | a block that runs when the lookup finds something (and the condition holds), with `name` bound inside it |
| `for each x in <list> [where condition]` | a block run once per row; the list is read once, before the block's first step |
| `answer ...`, `fail Code`, `commit error Code` | request endings (section 5) |

`for each` and `where` mean the same in a head, a view, a step, and a list:
one case per row, keeping those that hold. In a head or a view they are
lines; in steps, `for each` opens a block.

**Refusals.** Every action declares its refusal codes.

- **In a request,** a refusal fails the request with its own code (everything
  rolls back): the call is in plain sight on its line.
- **In a reaction,** a refusal that is not handled is a **fault**: a broken
  assumption, rolled back, reported with a trace id, never an answer code.
  The flow tree lists each such refusal and where it could come from.
- **Under a call,** `on Code: <one step>` handles that call's own refusal
  (never one raised by a reaction it sets off). The call's writes are undone
  first. The step is `ignore` (carry on), `fail Code2`, `commit error Code2`
  (requests), or a binding that supplies the call's output another way. A
  call whose output is used later may not simply `ignore`:

  ```text
  role = Roling.ensureRole (name, scope)
    on RoleExists: role = Roling.roleNamed (name, scope)
  ```

## 7. Views

A view is a named read, with a header like a concept query's signature.
Views never call actions.

```text
view signedInUser (session) : optional (user)
  user = Sessioning.current (session)

view mayModerate (user)
  where Roling.has (user, capability: Moderate) or Roling.isAdmin (user)

view feedFor (user, size: Count) : many (post, author, title)
  for each post in Publishing.published ()
  p = Posting.post (post)
  include author, title from p
  order by p.pinned descending, p.createdAt descending
  limit size

view threadStats (conversation) : (replies, lastActivity, participants)
  posts = publicPosts (conversation)
  replies = count (for each p in posts where exists Conversing.parent (p.node))
  lastActivity = max (for each p in posts select p.createdAt) otherwise none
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
  include replies, lastActivity, participants from threadStats (conversation)

view gradebook (course) : many (student, cells)
  for each student in Rostering.students (course)
  order by student.name
  cells : many (item, score, status)
    for each item in Grading.items (course)
    g = Grading.grade (student, item) otherwise none
    include score, status from g                      -- missing if there is no grade
```

- **The header** is a signature: no colon is a condition (true when the body
  yields a case); `: (fields)` exactly one row; `: optional (fields)`;
  `: many (fields)`. Inputs take types as request inputs do.
- **A `: (fields)` view is total:** its top level may not use `for each`,
  `where`, `limit`, `offset`, or a lookup (including `min`, `max`, `first`)
  without `otherwise none`; otherwise declare it `optional`. Its nested
  `: many` fields may. An `optional` view that yields a second row is a fault;
  to take the first matching row, write `limit 1`.
- **The body** is declarative, like a reaction's head: bindings, `for each`,
  `where`, then `order by` (keys separated by commas, each ascending unless
  `descending`; ties keep the list's order), and `limit` / `offset`. It must
  bind every field the header names; an input or a `for each` variable of the
  same name counts. `include author, title from p` binds the named fields
  from a row or a call (missing if the row is missing). View inputs are
  checked for kind only, as request inputs are. A binding whose lookup
  finds nothing leaves the case out; `otherwise none` keeps it with the field
  missing.
- **A nested list** is a field declared like a small view,
  `cells : many (item, score, status)`, with an indented body of the same
  kind.

## 8. Computations and constants

```text
computation notificationMail (kind: Notifying.Kind, subject: Notifying.Subject) : (text: Mailing.Text)
computation taskListKey (members: set of Accounting.User) : (key: Categorizing.Name)

constant staffCapabilities = [Grade, ManageRoster, Moderate]
```

A computation is declared with its full signature and written in Rust: the
build generates a `Computations` trait that the app implements. Computations
are pure: no state, no actions, never missing. Constants are literals or lists
of literals.

## 9. How a flow runs

- A request starts one flow, one transaction. Answers are sent after commit.
- When an action succeeds, its `when` reactions run at once, before the
  caller's next step. **All their heads are read first,** against the state
  right after the action, and their cases are fixed; then their bodies run,
  one reaction after another, depth first. So a reaction's head never sees
  what a sibling did: "when a post is purged, find its conversation" finds it
  even if a sibling deletes the post.
- Sibling bodies run in the order of the reactions' names. The order is a
  tie-breaker, not a promise, so the build points to where it could matter:
  - a reaction's body reads (a lookup in a step) a concept that a sibling, or
    what the sibling sets off, writes;
  - a reaction's head reads a concept that a sibling writes, and its body acts
    on that concept;
  - within a body, a step reads a concept written by the reactions that an
    earlier step on the same path set off (a step's own call is in plain
    sight and does not count).
  In tests and debug builds, the engine also checks one case the build cannot
  see: two siblings (with what each sets off) setting the same field of the
  same member to different values, or one adding and the other removing the
  same set member. That is a fault there. Adding or removing different
  members, and writes of equal values, do not count. Release builds simply
  use the name order.
- The build knows statically what every action can set off. A cycle of
  reactions, through `when` or `after` edges, is an error. For every request,
  the build writes its **flow tree**: each reaction and action it can set off,
  in order; the concepts each writes; each refusal that would fault; each
  error code it can answer; duplicate calls on two paths; and its `after`
  reactions, apart. A change to the tree (a rename that reorders siblings)
  shows in review.
- A fault (a bug) is never handled: the flow rolls back and the client gets an
  internal error with a trace id **(decided)**.

## 10. What the earlier language had that this one drops

- A name written twice meaning "equal" (unification): write `=`.
- A request as sibling rules with labels and opposite conditions.
- Visible request plumbing (request IDs, step rules, `earlier`).
- Reactions to faults.
- Triggers before an action runs, on refusals, on any action's outcome, and
  after a flow settles: none is used by commons; they can be added later.
- A trigger on every request: commons' session guard becomes a line each
  request already has (`signedInUser (session) otherwise NotSignedIn`); an
  expired session reads as none. Where an expired session must also be ended
  at once, the request does it explicitly and answers with `commit error`;
  otherwise a timer ends stale sessions (the outside-world piece).

## 11. Questions for the board

1. Missing values (section 3): `=`, `in`, and conditions are false;
   `!=`, ordering, and `not` on a maybe-missing value need the author to say
   what missing means. Right, and teachable?
2. Refusals: let through in requests; a fault in reactions unless handled;
   handlers catch only their own call's refusal.
3. `if let` for a binding block; `commit error` for "keep the writes, answer
   an error".
4. `after`: recorded with the commit, run once, cycles rejected.
5. The order rules and checks (section 9).
6. Anything commons does that v8 cannot express; anything that reads worse
   than it should.

## 12. Changes from v8

- A `: (…)` query given a non-member of its own concept's sets fails the
  request with `<Type>NotFound` at that line, as an action does; in a
  reaction it is a fault (Opus, round 3). A duplicate sentence removed.

## Changes from v7 to v8

- **Members are checked by the called signature:** an action taking a member
  of its own concept's sets refuses with a generated `<Type>NotFound` (let
  through in requests, a fault in reactions unless handled); queries find
  nothing; parameters are checked for kind only. The "client identity without
  a lookup" warning is gone (Opus M1, Astra 1, Neon).
- `limit` and `offset` are not allowed where a view promises exactly one row
  (Astra 2); `limit 1` takes the first matching row in an `optional` view.
- `after` runs end **done** or **failed** (committed), so effects happen at
  most once and recovery never repeats a failure (Astra 3).
- `x in Concept.Set`: top-level owned sets, matching member type; set names
  become interface (Neon, Opus S3). `and`/`or` narrow left to right.
- Session tokens come from a secure random source (Opus S1). `when started`
  siblings run in name order; no `after started`. The runtime sibling check
  includes adding and removing the same member; release builds use name
  order. Identities are guessable on the wire.

## Changes from v6 to v7

- `x in Concept.Set`: a membership test for an owned set, so a request can
  answer its own "not found" without the concept declaring a query (Q7).
- Lines continue onto `otherwise` and `on`.
- Settled: what "shown to be a member" means for the build warning; a
  wrong-kind identity answers `BadInput`; non-members fault at every call,
  so concepts need no "not found" refusals for their own identities;
  `when started` ordering and faults; view inputs checked for kind only;
  maybe-missing comparisons restrict only `!=`, ordering, and `not`.

## Changes from v5 to v6

- **Request inputs:** identities are checked for kind when decoded, not for
  membership; membership is the body's question, in its own order (v5 changed
  the answers of 8 of 10 commons requests and revealed existence before
  permission checks). A build warning for a client identity passed to an
  action without a lookup. Sessions are token values.
- `include fields from row` (no more two parenthesized lists in a row).
- `when started`, for what must exist from the start (the forum identity in
  commons, which binds Roling's context to `Hosting.Forum or
  Conversing.Conversation`).
- A comparison with a maybe-missing operand is maybe-missing (`not (a = b)`
  needs care too).
- Settled: wire shapes of query-bound fields; never-missing calls as
  arguments; total views' nested fields; the runtime sibling check counts
  conflicting field values only.

## Changes from v4 to v5

- **Missing values:** absence never makes a condition true; `!=`, ordering,
  and `not` on a maybe-missing value are build errors until handled; `none`
  literal; `exists` on lists and present `false` (Opus M1, Neon 1, Astra 4).
- **Refusals in reactions are faults unless handled;** handlers catch only
  their own call's refusal, undo its writes first, and may supply the output;
  `ignore` cannot leave a used output unbound (Opus M2, S2; Astra 1; Neon 3,
  5).
- **`after`:** recorded in the triggering commit (outbox), run once, ordered,
  independent, cycles through `after` rejected, failures never reach the
  request (Opus M3, Astra 3, Neon 5).
- **`commit error`** instead of `answer error` (Astra, Neon; Opus would drop
  it); `if let` for a binding block (Astra).
- **Views:** `: (fields)` views are total by construction; `optional` views
  fault on a second row; `include` always names its fields; multi-key
  `order by`, `limit`, `offset`; wire shapes keep field names (Neon 4, Opus
  S3, Astra 2, Neon S3).
- **Requests:** typed inputs and defaults; identity inputs checked when the
  request is decoded; all answers share one type (Opus S5, Neon S4).
- **Order:** the order is a tie-breaker; a runtime check in tests catches two
  siblings writing the same field; the flow tree prints the order and its
  changes (Neon 2, Opus S6, Astra).
- Computations take full signatures; `c.item` passes to `item`; loops read
  their list once; `select` may be left out; sort ties and `distinct` are
  stable; `for each` taught as one idea (Neon, Astra, Opus nits).
