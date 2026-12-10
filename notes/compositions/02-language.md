# The composition language

**Decided with the lead designer on 2026-12-07,** after eight rounds of the
advisory board (`../advisors/20-composition-language/`, all three HAPPY with
this text), the 32 commons compositions rewritten in it
(`drafts/language-v12-examples.md`), a sweep of all of commons, two fresh
weirdness and ergonomics checks, and reading and writing tests
(`drafts/reading-test/results.md`). Earlier drafts and reports are in
`drafts/`.

**Files** (decided 2026-12-07): concepts are `.concept` files; the app's
header and concepts list is one `.app` file (`Blog.app`, read by the `app`
crate: see [01-application-file.md](01-application-file.md)); reactions,
requests, views, computations, and constants are `.composition` files, read by
the `composition` crate. The `.app` file is kept separate so an app can be
built and read without compositions (for example, by a visual tool).

## 1. What it is for

An application is built from concepts that never call each other. The
composition language connects them, in `.composition` files compiled to Rust
**(decided)**:

- **reactions:** when an action succeeds in one concept, act in others;
- **requests:** what the outside world may ask (through HTTP, a command line,
  a WebSocket, or any other transport), the checks, the actions, the answer;
- **views:** named reads over several concepts: conditions, rows, response
  shapes;
- **computations:** pure functions written in code, called by name.

The bar: everything the course-forum app (commons) does, functionally,
written so a student new to concept design can read it and say what happens.
One deliberate difference **(decided)**: every flow is one transaction, so a
request that fails leaves nothing half done (commons, which has no
transactions, sometimes kept earlier writes after a later failure).

**Principles.**

1. A request reads top to bottom: every exit is on the line that causes it.
2. *When* something applies is declarative ("the `where` section decides,
   looking at the state right after the action"); *what to do* is a list of
   steps.
3. `=` only names a value, once, on the line that gives it its value. `is`
   compares. There is no implicit equality.
4. A missing value never makes a condition true by accident.
5. One way to write each thing; calls and view headers look like the
   `.concept` signatures. A name and its parentheses are written together
   (`Posting.post(post).author`); keywords keep their space (`answer (post)`,
   `: many (…)`).
6. The language stays small and closed: no `while`, no mutable variables, no
   recursion. Anything that needs real code is a computation or a view
   written in code.

## 2. Files, names, and lines

```text
Blog.app          app Blog / concepts ...           (the application file)
*.composition     reaction, request, view, computation, constant
```

- Indentation is two or four spaces per level, as in `.concept` files; `--`
  starts a comment. A line continues while a parenthesis or bracket is open,
  onto a next line that starts with `and` or `or`, onto a next line that is a
  suffix of the step above (`otherwise <Code | none>`, or a handler `on
  <Code>: <step>`), and onto `at "address"` in a request header, onto the `: …` result part of a
  long view or computation header (indentation
  of continued lines is free). Form decides, not position: `on = c.createdAt`
  and `answer = x` are naming lines; `answer (…)` ends a request.
- Reaction names are `UpperCamel`; requests, views, computations, constants,
  and variables are `lowerCamel`. Requests have a namespace of their own
  (nothing calls a request, so a request named `grant` does not clash with
  `grant = Roling.grant(…)`); views, computations, constants, and variables
  share one, and a name cannot be bound twice in one body. Names bound
  inside a `for each` block or a nested field are local to it. Error codes
  are `UpperCamel`, like refusal codes (`Forbidden`, `NotADraft`).
- Words of the language are words only where they act: `count`, `sum`, `min`,
  `max`, `distinct`, `first` only when called on a list; `answer`, `fail`,
  `check`, `commit` only at the start of a step; `at` only in a request
  header, after the inputs. Anywhere else a lowerCamel
  word may name an input, field, column, or part (commons answers fields
  named `count` and `answer`).
- `as` uses a concept a second time, with entirely separate state
  **(decided)**.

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
like a signature: `Posting.post(post)`, `signedInUser(session)`. Arguments
are by part name, as the `.concept` signatures name parts (a part's name is
its type's name unless written, **decided**): `(item: post)`. A bare name, or
a field `c.item`, passes to the part of the same name. A call with exactly one
part may leave out the label: `isReadable(question)`. If the concept later
adds a part, every such call stops compiling.

**Results.** In an expression, a one-column result is the value and a
several-column result is a row (`p.author`; a row's fields are the query's
part names, so `reviews(Item) : many (Review, Reviewer, Rating)` gives
`r.review`, `r.reviewer`, `r.rating`), which may also be taken apart:
`(conversation, node) = Conversing.start(item: post, at: now)`. A many-row
query or view is a list. The same holds for an action's outputs
(`Inviting.verify(code).address`). A several-column **action output** can be
named, but not answered or passed whole (a query's or view's row can): pick a column (`linked.seat`) or take it apart,
so a column an action adds for its reactions never changes what a client
receives. Adding a column to a query changes the other uses; the type checker
points to each. Taking a row apart works on lookups too: `(username, email) =
Authenticating.getById(user) otherwise UserNotFound`. On the wire, shapes keep their names:
a view's declared rows keep their column names, whether the view is answered
whole or as a nested field, so `view theSubscribersOf(conversation) : many
(user)` answered as `subscribers` and a field declared `present : many
(user)` both answer `[{"user": …}]` **(decided 2026-12-07, found by the
forum's fixture replay)**; a field bound to a several-column query answers
rows named by its columns; a field bound to a one-column query answers bare
values. In expressions a one-column result is still the value.

**Value types.** A concept's value types are known by name across the app:
`Posting.Content` and `Linking.Content` are one type, so a post's content
passes to Linking as it is; two different names need a computation
(`formattingSource(content: Posting.Content) : (source: Formatting.Source)`).
There are no built-in value types **(decided 2026-12-10,
[task](../engine/tasks/no-builtin-value-types.md); before, `Boolean`, `Count`,
`Text`, and `Time` were built-ins)**: every value type is defined by a
concept's implementation. Literals and the results of predicates have no type
of their own. Where a named type is expected, a literal or `count` converts
into it through that type (`engine::FromLiteral`, `engine::FromNumber`), `sum`
answers its elements' type, and `limit` and `offset` take any type that
implements `engine::PageBound`. A value used as a condition implements
`engine::Condition`, and `now` (for a composition that needs the request's
time) converts through `engine::FromClock`. A type's declared range for
unsigned literals is checked at build time; other conversions when they run. A
missing capability is a compile error naming the type and what the composition
asked of it ("`Status` cannot be used as a composition condition").

**Lookups.** A lookup is a call whose result may be missing (an `optional`
query or view, or a field reached through one), or an optional column. What
happens when it finds nothing depends on where it stands:

- named in a `where` section or a view body: the case is left out;
- named in a step: the line says (`otherwise Code` in a request,
  `otherwise none`, or `if name = ...`);
- anywhere else (a condition, an answer field): it is a missing value;
- as an argument, by what the called part accepts: an **optional part**
  receives the missing value and the call runs (`Rostering.students(section:
  none)`); a **required part** in a `where` section or a view body: the call
  is skipped and finds nothing (no row, or an empty list), even for a
  `: (…)` query, so the build treats such a call as a lookup; a required part in a step needs a present value, so bind it
  first (`otherwise none` does not make it present). A call that is never
  missing, such as a computation, may be an argument.

**Missing values.** `otherwise none` keeps a missing value, and `none` writes
one (`Tasking.create(title, assignee: none)`). A field of a missing row is
missing. `include` follows the same rule as `=`. In a view, the header
decides whether a field may be `null` (section 7). A value that may be
missing:

- may be answered (the client sees `null`, typed `T | null`), passed to an
  optional part, or tested with `exists x` / `no x`;
- in `is`, `in`, or used as a condition, makes it false (a missing value is
  nothing, not even another missing value; `x is none` and `x is not none`
  are rejected, with a message pointing to `no x` and `exists x`);
- may not be used with `is not`, `<`, `<=`, `>`, `>=`, or `not`: those would
  turn "missing" into "true", so the build asks the author to say what
  missing means. A comparison with a maybe-missing operand counts as
  maybe-missing itself, so `not (Posting.post(post).author is user)` needs
  the same care:

  ```text
  no owner or watcher is not owner
  ```

  `and` and `or` narrow from left to right: the right side of
  `no owner or …` runs only when `owner` is present, so `is not` is allowed
  there; likewise `exists x and x > 3`, `target is a Posting.Post and
  f(target)`, and `seat in Rostering.Seats and Rostering.isActive(seat)`
  (the membership test keeps the second call from answering
  `SeatNotFound`). `not (x in list)` is rejected when `x` may be missing, like
  `is not`. A build hint marks each condition line that can raise a generated
  `NotFound`, naming the call. An identity a concept answers from one of its
  own sets (`node = Conversing.nodeOf(item: post)`) counts as a member of
  that set until the flow writes to the concept; a concept that answers a
  non-member of its own set has a bug, and the run-time check faults
  **(decided 2026-12-07)**.

**Other expressions:** literals (`"text"`, `3`, `true`, `none`), lists
(`[Grade, Roster]`), classification values (`Draft`, resolved by the expected
type), constants, `now` (one instant per flow); `and`, `or`, `not`,
parentheses; `x is y`, `x is not y`; `<`, `<=`, `>`, `>=` (the build checks
the type can be ordered); `x in <list>`; `x in Concept.Set` tests whether an
identity is a member of a top-level set or seq that concept owns
(`seat in Rostering.Seats`), with no query needed (`x` must have that set's
member type, so a concept's set names are part of what compositions depend
on); `exists <lookup or list>` and `no <lookup or list>` (a present `false`
exists; an empty list has none), on calls that may find nothing (`optional`
or `many`), never on a `: (…)` query, where they would always hold: test
membership with `x in Concept.Set`, and a true/false query directly; `x is a Concept.Type` (or `is an`) narrows a
parameter filled by several types **(decided)**.

**Lists.** `(each x in <list> where <condition> select <expression>)` is
a list (without `select`, the elements themselves); `count`, `sum`, `min`,
`max`, `distinct`, `first` take a list. `min`, `max`, and `first` of an empty
list are missing; `distinct` keeps first occurrences. Rows keep the order of
the list they come from unless sorted.

## 4. Reactions

A reaction has three sections: **`when`** the trigger, **`where`** what
decides whether and for which cases it applies, **`then`** what it does.
Each takes one line, or an indented block.

```text
reaction UnpinReviewsOfArchived
  when Publishing.archive(item)
  where each review in Reviewing.pinned(item)
  then Reviewing.unpin(review)

reaction ArchiveUpheldPosts
  when Flagging.uphold(flag)
  where
    target = Flagging.flagDetails(flag).target
    target is a Posting.Post
  then Publishing.archive(item: target)

reaction ReplyNotifiesWatchers
  when Commenting.add(target: post, author) : (comment)
  where
    owner = Posting.post(post).author
    each watcher in Subscribing.subscribers(target: post)
    watcher is not author and watcher is not owner
  then Notifying.notify(recipient: watcher, kind: NewComment, subject: comment)

reaction PurgeClearsPost
  when Trashing.purge(item)
  then
    Formatting.clear(target: item)
    Linking.clearLinks(source: item)
    if Locking.isLocked(target: item)
      Locking.unlock(target: item)
    if post = Posting.post(item)
      Posting.delete(post)
    else if node = Conversing.nodeOf(item) where no Conversing.children(node)
      Conversing.remove(node)
```

**`when`** names one action, written like its signature, and matches every
successful call of it (from a request or from another reaction). Inputs are
bound by name; outputs after the colon; `part: name` renames, as in
arguments; only the parts used are written; `()` uses none. Several triggers
that bind the same names, with the same types, may share one body:
`when Accounting.register(user) or Accounting.signIn(user)`.

**`where`** lists facts, read top to bottom; each sees the names above it. A
case must satisfy all of them:

- `name = <lookup>`: names something that must exist; if it finds nothing,
  the case is left out;
- `each x in <list>`: one case per row;
- anything else is a condition the case must meet (`and` / `or` join
  conditions; a naming fact or an `each` stands on its own line). A call with
  a one-column true/false result is a condition (`Reviewing.isPinned(r.review)`).

Two independent per-row jobs on one trigger are two reactions, or `for each`
blocks in one `then`. Passing a row where an identity is expected gets the
hint "did you mean `r.review`?".

It reads like a description of a set ("each watcher of the post who is not
the author or the owner"), not like a loop. If no case remains, the reaction
does not run; that is not an error. A reaction with nothing to decide has no
`where`.

**`then`** runs once per case: steps (section 6).

**After commit.** A reaction written with `after` instead of `when` runs in
its own flow once the triggering flow has committed, so its failure cannot
undo what triggered it:

```text
reaction NotificationQueuesEmail
  after Notifying.notify(recipient, kind, subject, at) : (notification)
  where address = Accounting.email(user: recipient)
  then Mailing.enqueue(to: address, text: notificationMail(kind, subject), key: notification, at)
```

- **Delivery:** each pending `after` run is recorded in the triggering commit.
  Its own flow ends it in one of two final states: **done** (its writes commit
  with the mark) or **failed**, with a trace id (its writes are discarded and
  the failure is committed). So its writes take effect at most once; after a
  crash, a run whose outcome never committed runs again, and a failed run is
  never retried and never blocks the next. Outside effects (sending the mail)
  belong to a concept that performs them after its own commit (the
  outside-world piece).
- Its `where` reads the committed state; `now` is its own flow's instant (pass
  the trigger's time explicitly, as `at` above). It runs once per triggering
  call; several run in the order of their triggering calls, then of their
  names; each is independent of the others' failures, and sees what earlier
  ones committed. A failure never reaches the original request's answer.

**At startup.** `when started` triggers in the startup flow, which runs on
every start before any request, after the concepts' starting values are set:
an application uses it to create what must exist from the beginning
(`when started` / `then Hosting.ensureForum()`). It cannot share a body with
other triggers; several run in name order; there is no `after started`. A
fault in the startup flow stops the application from starting.

## 5. Requests

```text
request publishPost(session, post)
  user = signedInUser(session) otherwise NotSignedIn
  check Posting.post(post).author is user otherwise Forbidden
  publishedAt = Publishing.publish(item: post)          -- NotADraft answers NotADraft
  answer (publishedAt)

request deletePost(session, post) at "/posts/delete"
  user = signedInUser(session) otherwise NotSignedIn
  existing = Posting.post(post) otherwise PostNotFound
  check not Trashing.isTrashed(item: post) otherwise NotFound
  check existing.author is user otherwise Forbidden
  node = Conversing.nodeOf(item: post) otherwise NotFound
  check no Conversing.children(node) otherwise PostHasReplies
  Posting.delete(post)
  answer (post)

request recentPosts(session, size: Count = 20)
  user = signedInUser(session) otherwise NotSignedIn
  answer feedFor(user, size)
```

- **Inputs** are named in the header. A type is inferred from use or written
  (`size: Count`); an input whose type cannot be found is an error. `user as
  target` gives an input a local name while the client still sends `user`, so
  a habit such as `check mayManageRoster(user)` cannot check the wrong person
  when the input is someone other than the caller. `optional
  note` may be left out or sent as `null`; `size: Count = 20` has a default.
  An identity input is checked for its **kind** when the request is decoded,
  not for membership; a malformed or wrong-kind identity answers `BadInput` (a
  client bug). Identities are sequential on the wire, so a client can guess
  them: no permission may depend on an identity being unguessable.
- **Requests do not know where they come from.** A request is shorthand for
  a reaction to the built-in Requesting concept: a request arrives with its
  inputs, and `answer`, `fail`, or `commit error` respond. Transports (HTTP, a
  command line, WebSockets, others) deliver requests and carry the answers
  back; they are configured outside the language. **`at "address"`** gives a
  request the address transports use (an HTTP path such as `"/posts/delete"`,
  a command such as `"posts delete"`, a message name); without it, the
  request's name. Error codes are transport-neutral; each transport maps
  them (to HTTP statuses, exit codes, and so on).
- **The body is steps** (section 6). Every path ends in exactly one of:
  - `answer (fields)` (bare names, fields answered under their own name as
    `account.username` answers `username`, or `name: expression`) or
    `answer <view or query call>` (its shape, field names kept; a call that
    may find nothing is named first, with `otherwise`): commit, answer. All
    answers of one request have one type; where one answer has a field the
    other lacks, the other writes it as missing (`email: none`), and takes its
    type from the first.
  - `fail Code`: roll everything back, answer the error;
  - `commit error Code`: keep the writes so far, answer the error (for
    example, ending an expired session and answering `Unauthorized`).
  The checker rejects a request with a path that ends without one.
- **Members, checked at the call** (decided as a boundary check; v10 states
  what it gives). An action that takes a member of one of **its own concept's
  sets** refuses with a generated `<Part>NotFound`, named after the part
  (`post: Post` gives `PostNotFound`, `parent: Node` gives `ParentNotFound`),
  when that identity is not a member; concept code never sees a non-member.
  Like any refusal, it is let through in a request, after the checks written
  above the call, and is a fault in a reaction unless handled; `on
  PostNotFound: fail Forbidden` hides existence where needed. A concept may
  also refuse a member with that same code on purpose, to hide it. A **query**
  given a non-member of its own concept's sets: an `optional` or `many` query
  finds nothing; a `: (…)` query, which promises a row, fails the request
  with `<Part>NotFound` at that line (in its steps and the views they call),
  before any `otherwise` of the line, so checks written above it still come
  first; in a reaction (any section, and the views it calls) it is a fault,
  since the `where` section saw a member right after its trigger. A view
  takes its caller's context. A **parameter** (an identity from another
  concept, such as Bookmarking's `Target`) is checked for kind only, never for
  membership, so cleaning up after a deleted post works. A concept needs no
  "not found" refusal of its own for its own identities; if it declares one
  on purpose (to hide a member), the build checks that its name is the
  generated one, and one handler catches both origins. A request that wants
  the answer at a point of its choosing writes `check seat in Rostering.Seats
  otherwise SeatNotFound` or a lookup with `otherwise`.
- **Sessions** are token values, not identities: an unknown or expired token
  reads as none in `signedInUser(session) otherwise NotSignedIn`. A token is
  a credential, so it comes from a secure random source (an engine call
  separate from the replayable `random`).
- **Generated for clients:** the answer type, and every error code the request
  can answer (its own, and the refusals it lets through), with where each
  comes from.

## 6. Steps (request bodies and reaction `then` sections)

| Step | Meaning |
| --- | --- |
| `Concept.action(args)` | call an action; its `when` reactions run before the next step |
| `name = expression` | name a value (for an action: its output or output row) |
| `name = <lookup> otherwise Code` | request only: fail with `Code` if nothing is found |
| `name = <lookup> otherwise none` | keep a possibly missing value |
| `check condition otherwise Code` | request only: fail with `Code` unless it holds |
| `if condition` / `else if` / `else` | blocks |
| `if name = <lookup> [where condition]` | a block that runs when the lookup finds something (and the condition holds), with `name` named inside it |
| `for each x in <list> [where condition]` | a block run once per row; the list is read and filtered once, when the loop starts (check something again at each row with an `if` inside) |
| `answer ...`, `fail Code`, `commit error Code` | request endings (section 5) |

**`each` describes items; `for each` loops over a block.** `each` appears in
`where` sections, view bodies, and lists inside expressions, and never opens
a block; `for each` appears only in steps and always does. `where` after
`if name = …` or `for each …`, and inside a list, means what it means in a
`where` section: keep the cases where it holds. A handler (`on Code: …`)
sits under a step that calls exactly one action; split the step otherwise.

**Refusals.** Every action declares its refusal codes.

- **In a request,** a refusal fails the request with its own code (everything
  rolls back): the call is in plain sight on its line.
- **In a reaction,** a refusal that is not handled is a **fault**: a broken
  assumption, rolled back, reported with a trace id, never an answer code. In
  an `after` flow or the startup flow there is no request to answer, so a
  `fail` (a handler's or a fault) marks the `after` run failed or stops the
  start.
  The flow tree lists each such refusal and where it could come from. To make
  a reaction's refusal the request's answer on purpose, handle it: `on
  NotPublished: fail NotPublished`.
- **Under a call,** `on Code: <one step>` handles that call's own refusal
  (never one raised by a reaction it sets off), also when the call sits inside
  an expression. The call's writes are undone first. The step is `ignore`
  (carry on), `fail Code2`, `commit error Code2` (requests), or a naming step
  that supplies the call's output another way. A call whose output is used
  later may not simply `ignore`:

  ```text
  role = Roling.ensureRole(name, scope)
    on RoleExists: role = Roling.roleNamed(name, scope)
  ```

## 7. Views

A view is a named read, with a header like a concept query's signature.
Views never call actions. Its body is a `where` section without the keyword.

```text
view signedInUser(session) : optional (user)
  user = Sessioning.current(session)

view mayModerate(user)
  Roling.has(user, capability: Moderate) or Roling.isAdmin(user)

view feedFor(user, size: Count) : many (post, author, title)
  each post in Publishing.published()
  p = Posting.post(post)
  include author, title from p
  order by p.pinned descending, p.createdAt descending
  limit size

view threadStats(conversation) : (replies, optional lastActivity, participants)
  posts = publicPosts(conversation)
  replies = count(each p in posts where exists Conversing.parent(p.node))
  lastActivity = max(each p in posts select p.createdAt)
  participants = distinct(each p in posts select p.author)

view homeFeed() : many (conversation, optional category, tags, locked, post,
                         replies, optional lastActivity, participants)
  each c in Conversing.byLastActivity()
  intact(c.item)
  conversation = c.conversation
  category = Categorizing.home(item: c.item)
  tags = Tagging.tags(target: c.item)
  locked = Locking.isLocked(target: c.conversation)
  p = Posting.post(post: c.item)                       -- no post: the row is left out
  post : (author, content, createdAt)                  -- a nested row
    include author, content, createdAt from p
  include replies, lastActivity, participants from threadStats(conversation)

view gradebook(course) : many (student, cells)
  each student in Rostering.students(course)
  cells : many (item, optional score, optional status)
    each item in Grading.items(course)
    include score, status from Grading.grade(student, item)   -- null if there is no grade
  order by student.name
```

- **The header** is a signature: no colon is a condition (true when the body
  yields a case); `: (fields)` exactly one row; `: optional (fields)`;
  `: many (fields)` (a body with no `each` yields zero or one row). **A field
  that may be `null` is marked `optional` in the header**: `view inbox(user) :
  many (notification, kind, optional post)`. A lookup or `include` that fills
  only `optional` fields keeps the row when it finds nothing, with those
  fields `null`; any other lookup that finds nothing leaves the row out; the
  build requires `optional` on every field that can be `null`, and needs no
  `otherwise none` on such a line. Names that are not header fields keep the
  rules of section 3. Inputs
  take types as request inputs do and are checked for kind only.
- **A `: (fields)` view is total:** its top level may not use `each`, a
  condition, `limit`, `offset`, or a lookup that could drop its row
  (including `min`, `max`, `first`); a lookup that fills only `optional`
  header fields, or has `otherwise none`, cannot. Otherwise declare the view
  `optional`. Its nested fields may. An `optional` view that yields a second row is a fault; to take the
  first matching row, write `limit 1`.
- **The body** lists facts like a reaction's `where`: every line is a fact
  (names, `each`, conditions), never an action. A bare line must be true or
  false; a bare call that returns a row gets the hint "did you mean `exists
  …`, `x in Concept.Set`, or `p = …`?". Name condition views and true/false queries as predicates
  (`isIntact`, `hasChildren`, `mayModerate`). Then `order by` (keys separated by commas, each ascending
  unless `descending`; ties keep the list's order), and `limit` / `offset`.
  It must name every field the header names; an input or an `each` variable
  of the same name counts. `include author, title from p` names the listed
  fields from a row or a call. `order by`, `limit`, and `offset` come last,
  after every fact, and apply to the rows of the body they end (a nested
  field's own body included).
- **A nested field** is declared like a small view, `cells : many (item,
  optional score, optional status)` or `post : (author, content, createdAt)`, with an indented
  body of the same kind. A nested `: (fields)` field must be total, like a
  `: (fields)` view; `: optional (fields)` gives `null` when it finds nothing.
  To leave the outer case out instead, name the lookup in the outer body.
- **A view written in code** (specified now; built when an application first
  needs one): in place of a body, it says which concepts it reads, and its
  header gives full types:

  ```text
  view relayLegs(relay: Relaying.Relay)
      : many (leg: Relaying.Leg, runner: Rostering.Runner, distance: Relaying.Distance)
    reads Relaying, Rostering
  ```

  The build generates a function for the application to implement, with
  read-only access to exactly those concepts' queries and membership tests
  (never their state, never actions), on the caller's flow. Callers see an
  ordinary view. It must be deterministic (no clock, no input or output) and
  bound its own walks. On the handle, a `: (…)` query returns `Result<Row,
  NotFound>` and the code passes it on with `?`; `optional` and `many`
  queries return `Option` and `Vec`; the function returns `Result<…,
  NotFound>`, and the caller turns a `NotFound` into the request's code or a
  fault in a reaction, as for any view. The flow tree lists the codes it can
  produce. The build
  treats it as reading all the listed concepts. A computation works on values
  you give it; a view can look things up.

## 8. Computations and constants

```text
computation notificationMail(kind: Notifying.Kind, subject: Notifying.Subject) : (text: Mailing.Text)
computation taskListKey(members: set of Accounting.User) : (key: Categorizing.Name)

constant staffCapabilities = [Grade, ManageRoster, Moderate]
```

A computation is declared with its full signature and written in code: the
build generates a `Computations` trait that the application implements.
Computations are pure: no state, no actions, never missing. They may use
fixed configuration the application gives them at startup (a public URL, the
check of a setup secret). Constants are literals or lists of literals.

## 9. How a flow runs

- A request starts one flow, one transaction **(decided)**. Answers are sent
  after commit.
- When an action succeeds, its `when` reactions run at once, before the
  caller's next step. **All their `where` sections are read first,** against
  the state right after the action, and their cases are fixed; then their
  `then` sections run, one reaction after another, depth first. So a
  reaction's `where` never sees what a sibling did: "when a post is purged,
  find its conversation" finds it even if a sibling deletes the post.
- Sibling `then` sections run in the order of the reactions' names. The order
  is a tie-breaker, not a promise, so the build points to where it could
  matter:
  - a reaction's `then` reads (a lookup in a step) a concept that a sibling,
    or what the sibling sets off, writes;
  - a reaction's `where` reads a concept that a sibling writes, and its `then`
    acts on that concept;
  - within a `then` or a request, a step reads a concept written by the
    reactions that an earlier step on the same path set off (a step's own
    call is in plain sight and does not count).
  In tests and debug builds, the engine also checks one case the build cannot
  see: two siblings (with what each sets off) setting the same field of the
  same member to different values, or one adding and the other removing the
  same set member. That is a fault there. Adding or removing different
  members, and writes of equal values, do not count. Release builds simply
  use the name order.
- The build knows statically what every action can set off. A cycle of
  reactions, through `when` or `after` edges, is an error. For every request,
  the build writes its **flow tree**: each reaction and action it can set off,
  in order; the concepts each writes and each view written in code reads; each
  refusal that would fault; each error code it can answer, including generated
  `NotFound`s that replace a concept's own code; duplicate calls on two paths;
  each client identity that reaches another concept's action without a
  membership test on its path; and its `after` reactions, apart. A change to
  the tree (a rename that reorders siblings) shows in review.
- A fault (a bug) is never handled: the flow rolls back and the client gets an
  internal error with a trace id **(decided)**.

## 10. What the earlier language had that this one drops

- A name written twice meaning "equal" (unification): write `is`.
- A request as sibling rules with labels and opposite conditions.
- Visible request plumbing (request IDs, step rules, `earlier`).
- Reactions to faults.
- Triggers before an action runs, on refusals, on any action's outcome, and
  after a flow settles: none is used by commons; they can be added later.
- A trigger on every request: commons' session guard becomes a line each
  request already has (`signedInUser(session) otherwise NotSignedIn`); an
  expired session reads as none. Where an expired session must also be ended
  at once, the request does it explicitly and answers with `commit error`;
  otherwise a timer ends stale sessions (the outside-world piece).
- Writes kept after a later failure: flows are transactions **(decided)**;
  where keeping writes is the point, `after` and `on Code: commit error Code`
  say so.
- Requests that never answer: every path answers.

## 11. Known gaps

- A required request input whose value may be `null` (commons' note follow-up
  date requires the key but accepts `null`) is written `optional` here, which
  also accepts a missing key.
- Turning an identity into text and back is not possible (identities are
  opaque); commons' task-list keys are redesigned to store members as
  identities instead (see `concept-changes-before-after.md`). Reading
  identities out of text (links in content) is a computation that gets the
  app's `WireCx` (decided 2026-12-07, round 23).
- A lookup that falls back to another lookup (a role by id, otherwise by
  name, in the forum's `revokeRole`) takes two branches that repeat the
  rest of the body. Candidate if more cases appear: a lookup's `otherwise`
  naming a second lookup.

## 12. Changes

**From v11 to v12** (two fresh weirdness and ergonomics checks on commons'
oddest cases, and the board's seventh round, judged by "as small as possible,
very comfortable"):

- `optional` on view header fields decides whether a row survives a missing
  lookup; no `otherwise none` needed there (all three).
- A several-column action output cannot be answered or passed whole (all three).
- `exists` / `no` only on calls that may find nothing; membership through
  `x in Concept.Set`, which narrows the rest of an `and`; a hint on condition
  lines that can raise a generated `NotFound`; `not (x in list)` follows the
  missing-value rule (Astra, Neon; Opus preferred probes that never fail).
- `for each … where` filters once when the loop starts; `fail` in `after` and
  startup flows; `order by` / `limit` / `offset` last (all three).
- Requests have their own namespace; one-part calls may leave out the label;
  taking a row apart works with `otherwise`; `answer` of a call that may find
  nothing names it first (all three).
- A missing answer field is written `email: none` and takes its type from the
  other answer (Astra; Neon wanted a subset rule; Opus implicit unification).
- `user as target` for a request input (Opus, Astra; Neon dropped it).
- Line continuation by grammar, not by a word at the start of a line (Opus,
  Neon).
- A concept may declare its own `<X>NotFound` only with the generated name.
- Not added: `include all` (all three).
- Requests are transport-neutral: shorthand for the built-in Requesting
  concept; `at "address"` is whatever address transports use (an HTTP path, a
  command, a message name); error codes are mapped by each transport (the
  lead designer).
- Tooling, in the first build: the flow tree in two phases (decide, then
  act), warnings naming the sibling, the write, and the read; a hint when a
  missing argument skips a `many` call; every refusal traced to its action.

**From v10 to v11** (the board's fifth round):

- `each` describes items (in `where`, view bodies, and lists in
  expressions); `for each` only loops over a block in steps (all three
  advisors).
- A missing argument follows the called part: optional parts receive `none`;
  required parts skip the call in declarative sections and need a present
  value in steps (Astra).
- `include … from <lookup>` leaves the case out like `=`, unless `otherwise
  none` (Neon).
- View conditions stay bare: every line is a fact, a hint for a bare
  row-valued call, predicate names (all three).
- A view written in code returns `Result<…, NotFound>`; its handle's `: (…)`
  queries return `Result` (Opus); its codes appear in the flow tree (Astra).
- A handler sits under a step with exactly one action call (Astra); the
  `homeFeed` example fixed (Astra, Neon); `where` as a guard explained.
- Style, not a rule: put in `where` only what decides (Opus).
- From the writing test: row field names come from the query's part names;
  a one-column true/false call is a condition; two independent per-row jobs
  are two reactions or two loops; `answer` may give a query's row directly; a
  hint for a row passed where an identity is expected. Generated
  `NotFound` codes are shown with their types in client error lists (Opus).

**From v9 to v10:**

- **Syntax** (the lead designer): a reaction has `when`, `where`, and `then`
  sections; everything that decides whether and for which cases it applies is
  in `where` (names that must exist, `each`, conditions); view bodies are
  `where` sections without the keyword; `each` describes cases, `for each` is
  a loop in steps and always opens a block; `is` / `is not` compare, `is a` /
  `is an` checks a kind; `=` only names, so `if let post = …` is `if post =
  …`.
- **Views written in code** with `reads`, specified now (round 21).
- **From the v9 examples:** generated not-found codes are named after the part;
  the flow tree lists client identities reaching another concept's action
  unchecked; a handler binds to its call even inside an expression; a
  generated `NotFound` comes before the line's `otherwise`; `x in
  Concept.Set` covers top-level sets and seqs.
- **From the v10 examples:** `and` / `or` join conditions only (naming facts
  on their own lines); `x is none` is rejected in favour of `no x`; nested
  one-row fields are total or `optional`; `at` is a word only in a request
  header.
- **From the commons sweep:** a call with a missing argument finds nothing in
  a `where` section or a view body; words of the language are words only
  where they act; a concept may refuse with the generated not-found code to
  hide a member; computations may use fixed startup configuration; optional
  inputs may be `null`; `include` never leaves a case out; nested one-row
  fields; a `: many` view without `each` yields at most one row; `is a`
  narrows in `and` / `or`; request names are unique; flows stay transactions
  (commons' partial writes after failures are dropped on purpose).
