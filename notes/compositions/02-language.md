# The composition language

## 1. What it is for

Concepts implement their own actions and queries. Compositions connect them.

- A reaction runs steps in response to a successful action or at startup.
- A request names what a caller can ask for and gives the steps and answer.
- A view reads and shapes data from concepts.
- A computation calls a value function implemented in Rust.
- A constant names a literal or list of literals.

A request reads top to bottom. A reaction separates the facts that select
its cases from the steps that act on them. The flow sets the transaction
boundary for writes.

## 2. Files, names, and lines

The [application file](01-application-file.md) supplies the concept instances
and parameter bindings. Put composition declarations in `.composition`
files. The build checks the declarations together and generates Rust.
Changing a composition requires a rebuild.

A level of indentation is any number of spaces or one tab, the same
throughout the file. `--` starts a comment outside a string. A line can
continue within open parentheses or brackets, or on a line that begins
with `and`, `or`, or an `otherwise` suffix. A request's `at "address"`
and a view's or computation's result signature can start on continuation
lines. These continuations do not set indentation. A refusal handler is
a separate line attached to the preceding step.

Reaction names start with an uppercase letter. Requests, views, computations,
constants, and variables start with a lowercase letter. Error codes start
with an uppercase letter. Requests have their own namespace and their
addresses must be unique. Views, computations, and constants share a
namespace. A binding must have a name distinct from these declarations
and from the names already in scope. A block or nested field can introduce
local names. The grammar reads words in context, so `answer = x` binds a
name and `answer (x)` ends a request.

The examples use the [Blog fixtures](../../fixtures/compositions/examples/blog/)
and their [app file](../../fixtures/apps/examples/Blog.app).

## 3. Values, lookups, and missing values

### Calls and results

Call parts by name, as in `Publishing.status(item: post)`. A bare name
or a field supplies the part with that name, so `Posting.create(author,
body)` supplies `author` and `body`. A call with one input can omit its
label, as in `Posting.postDetails(post)`. Omitting an optional argument
supplies a missing value.

An expression uses a one-column result as the value and a result with
several columns as a row. A row's fields come from the signature's part
names. `details.author` selects one field and
`(author, body) = Posting.postDetails(post) otherwise PostMissing`
takes the row apart in signature order. A `many` result is a list.
Select fields from a multi-part action output before passing or answering
them, so adding a part for a reaction leaves the client's shape alone.

On the wire, answering a view directly or using its call as a named answer
field preserves the view's declared field names. For a one-column `many`
view declaring `(user)`, the result is a list of objects with a `user` field.
Nested fields declared as rows also keep their field names. Query results
use objects for several columns and bare values for a single column.

### Value types

Value types are defined by concepts and shared by name across the app.
`Posting.Content` and `Linking.Content` name the same value type when both
concepts declare it. Use a computation to convert between different named
types.

The language has no built-in named value types. Rust implementations supply
capabilities for composition operations. Text and flag literals use
`engine::FromLiteral` when converted to a named value type. Numeric literals
and `count` use `engine::FromNumber`. A declared unsigned literal range can
be checked at build time. Other conversions can fail when they run.
`sum` uses the element type's `engine::Sum`. `limit` and `offset` use
`engine::PageBound`. Conditions over named value types use
`engine::Condition`. `now` gives the flow's instant and converts to a named
type through `engine::FromClock`. An absent Rust capability fails the build.

### Lookups

A lookup may find nothing. Examples include an optional query result, an
optional field, and a field reached through a missing row.

- A naming fact or `include` in a `where` section or view body keeps only
  cases where the value exists. In a view, a declared optional field or
  `otherwise none` keeps the case with the field missing.
- A naming step uses `otherwise Code` in a request, `otherwise none` to
  retain the missing value, or `if name = …` to branch on presence.
- An optional argument receives a missing value and the call runs. In a
  fact or filter, a missing value for a required argument skips the call
  and gives a missing result or an empty list for a `many` call. The
  checker warns about a `many` call that can be skipped. In a step or answer
  expression a required argument needs a present value outside such a
  filter. Test for presence or bind it before making the call.
- `none` writes a missing value explicitly. An optional answer field with
  a missing value is `null` on the wire.

### Conditions and lists

`=` binds a name. `is` and `is not` compare values. Ordered comparisons
use `<`, `<=`, `>`, and `>=` and require an ordered type. A missing value
makes `is`, `in`, and a bare condition false. Use `exists x` or `no x` to
test presence. A present `false` exists and an empty list has no items.
Use a required one-row query's result as a value or condition. A presence
test needs a possibly missing value or a list.

`is not`, ordered comparisons, and `not` require present operands.
`and` and `or` evaluate from left to right and use what earlier tests
establish. In `no owner or watcher is not owner`, the second test runs only
when `owner` is present.

`x in list` tests list membership. `x in Concept.Set` tests membership of
a top-level set or seq the concept owns. `x is a Concept.Type` and
`x is an Concept.Type` test an identity's kind and narrow its type on the
matching path.

Use brackets for list literals. A comprehension
`(each x in items where condition select expression)` builds a list.
`where` and `select` are optional. Without `select`, it keeps the elements
themselves. `count`, `sum`, `min`, `max`, `distinct`, and `first` take a
list. `min`, `max`, and `first` find nothing on an empty list. `distinct`
keeps first occurrences.

## 4. Reactions

```text
reaction ArchiveFlaggedPosts
  when Flagging.uphold(flag)
  where
    target = Flagging.flagDetails(flag).target
    target is a Posting.Post
  then
    Publishing.archive(item: target)
      on NotPublished: fail NotPublished

reaction EnsureAuthor
  when Posting.create(author) or Announcements.create(author)
  where author in Accounting.Users
  then Sessioning.start(subject: author)
```

**`when`** matches a successful action call from a request or reaction.
Write the action and bind the parts the reaction uses. Inputs go inside
the first parentheses and outputs follow the colon. `part: local` renames
a part and `()` binds no parts. Triggers joined by `or` must bind the same
names with the same types.

**`where`** lists facts, read top to bottom. Each can use the names above
it. A naming fact binds a value needed by the case. `include` binds fields
from a row. `each x in list`
produces a case for each element. A bare condition filters the cases.
`and` and `or` join conditions. Keep naming facts and `each` on their own
lines. Omit `where` if the reaction applies to every matching call.

**`then`** runs its steps once per selected case. With no selected cases
the reaction does nothing. See [Steps](#6-steps-request-bodies-and-reaction-then-sections).

### After commit

```text
reaction LabelPublishedPosts
  after Publishing.publish(item: post) : (publishedAt)
  where
    each topic in Topics.categories()
    details = Posting.postDetails(post)
    topic.name is labelFor(details.body, at: publishedAt)
  then Topics.add(topic.category, item: post)
```

An `after` reaction runs in a separate flow. The triggering flow queues it
with the bound inputs and outputs. A durable commit saves the pending run.
Calls queue their matching reactions in name order. The runner drains
pending runs in queue order. A run selects its cases from
the committed state it sees when it starts. `now` is the run's instant.
Bind the trigger's time as a part if the reaction needs it.

A successful run removes its pending entry in the same commit as its writes.
A failed run rolls back its writes. A separate flow archives the failure
and removes the pending entry. The runner then proceeds to the next run.
If failure recording cannot finish, draining can stop with the entry still
pending. After recovery, a durable pending entry is eligible to run again.
The triggering flow stays committed. A run that blocks draining can affect
the transport's response. See [HTTP transport](../engine/07-http-transport.md).

For effects such as sending mail, a flow records the work and a driver
performs it after commit. See [Effects and drivers](../engine/10-effects-and-drivers.md).

### Startup

```text
reaction StartBlog
  when started
  then
    Topics.create("Featured")
      on DuplicateName: ignore
```

The startup flow runs on each start, after state installation and any
journal recovery, before the app serves requests. Startup reactions run in
name order. `when started` stands alone as a trigger. A failure in startup
prevents the app from starting.

## 5. Requests

```text
request publish(token, post) at "/posts/publish"
  user = signedInUser(token) otherwise NotSignedIn
  details = Posting.postDetails(post) otherwise PostMissing
  check details.author is user otherwise Forbidden
  publishedAt = Publishing.publish(item: post)
    on NotADraft: fail AlreadyPublished
  answer (publishedAt)

request feed(size: Count = 20)
  answer recentPosts(size)
```

Inputs are named in the header. Write a type or let the checker infer it
from use. A fixed default such as `size: Count = 20` applies when the key is
absent. An `optional` input accepts omission or `null`. `user as target`
uses `target` in the body while the client sends `user`.

The generated request registry exposes the address, input and answer
shapes, and possible error codes. A transport delivers inputs and returns
the result. `at "address"` supplies the address, which defaults to the
request name. HTTP uses it as a path. The transport maps error codes to
its own response conventions. See [HTTP transport](../engine/07-http-transport.md).

Every path through the steps must end with one of these forms.

| Ending | Result |
| --- | --- |
| `answer (fields)` or `answer queryOrView(args)` | Answer successfully. For a write request, commit its writes. |
| `fail Code` | Answer with the error and roll back writes. |
| `commit error Code` | Answer with the error and keep the writes so far, for example to invalidate a session and answer `Unauthorized`. |

Fields in `answer (fields)` can be names, projections such as
`details.author` (which answers `author`), or `name: expression`. Bind a
lookup that may miss before answering it as a whole. Every success path
must give the same shape. Give a missing field explicitly as
`email: none` when another path supplies the value.

### Members checked at the call

Request decoding checks identity syntax and allowed origins. A malformed
or wrong-kind identity answers `BadInput`. Identities have sequential
numbers on the wire and are guessable. Use authorization checks to decide
who may act on a member. In Tasks, `assignTask` requires an active user
and checks that the proposed assignee belongs to `Authenticating.Users`.
`Sessioning` generates the token with entropy and answers no user for an
unknown or expired token. [Task requests](../../example-apps/tasks/app/compositions/tasks.composition)

Generated calls check inputs whose type belongs to a set or seq the
called concept owns. The call checks membership before running concept
code.

| Call with a missing owned member | Result |
| --- | --- |
| Action | Refuses with `<Part>NotFound`, for example `ParentNotFound` for `parent: Node`. A request can handle it with `on ParentNotFound: …`. |
| Optional or many query | Returns no row or an empty list. |
| Required one-row query | Raises `<Part>NotFound` in the caller's context, before any `otherwise` on that line. It answers the code in a request and faults in a reaction. |

A concept can also declare the same action refusal code on purpose, for
example to hide a member. One handler catches either origin. An
unhandled action refusal in a reaction faults. A view uses the context of
its caller. Parameter identities from other concepts retain their kinds
and can still be passed after their source member has been removed.

A request can test membership earlier with
`check seat in Rostering.Seats otherwise SeatNotFound`. A concept call that
returns an identity from one of its own sets checks that it is a member.
The flow analysis can use this check as proof of membership until a write
may invalidate it. The checker warns when a condition can raise a generated
`NotFound`.

## 6. Steps (request bodies and reaction `then` sections)

| Step | Meaning |
| --- | --- |
| `Concept.action(args)` | Call an action. Its `when` reactions finish before the next step. |
| `name = expression` | Name a value, including an action output. |
| `name = lookup otherwise Code` | In a request, fail with the code if the lookup misses. |
| `name = lookup otherwise none` | Keep the value even when missing. |
| `check condition otherwise Code` | In a request, fail with the code unless the condition holds. |
| `if condition`, `else if`, `else` | Select a block of steps. |
| `if name = lookup where condition` | Run the block when the lookup finds a value and the optional condition holds. The name is local to the block. |
| `for each x in list where condition` | Read the list and apply the optional filter when entering the loop. Run the block once for each selected element. |
| `answer …`, `fail Code`, `commit error Code` | End the request. In a reaction, `fail Code` ends the containing flow with that code. |

`each` selects cases in facts and comprehensions. `for each` runs a block
of steps. Use a condition inside the block when each iteration needs to
read state that a preceding iteration may have changed.

An unhandled action refusal fails a request with the refusal code. In a
reaction, it faults the flow. Attach `on Code: …` under a standalone action
call or a naming step containing exactly one action call. The handler
matches that action's own refusal, including inside an expression.
Refusal rolls back the action's writes before the handler runs.
A failure arising from an action's reactions bypasses the handler.

A handler can `ignore`, `fail Code`, `commit error Code` in a request, or
name replacement values for the step's outputs. If a handler ignores a
refusal, the step's outputs must be unused on the continuing path.

```text
user = Accounting.register(name)
  on DuplicateName: user = Accounting.user(name) otherwise RegistrationFailed
```

## 7. Views

A view is a named read. The header gives its inputs and result. A
declarative view evaluates facts in order, as in a reaction's `where`.
Names established by inputs and facts fill the declared fields.
`include body from details` binds a field from a row or call.

```text
view signedInUser(token) : optional (user)
  user = Sessioning.current(token)

view recentPosts(size: Count) : many (post, body, optional status, topics)
  each published in Publishing.published()
  post = published.item
  details = Posting.postDetails(post)
  include body from details
  status = Publishing.status(item: post)
  topics : many (category)
    each category in categoriesFor(post)
  order by published.publishedAt descending, body
  limit size
  offset 0
```

| Header result | Meaning |
| --- | --- |
| No result annotation | A condition. True if the body yields a case. |
| `: (fields)` | Exactly one row. The body at this level must preserve its case. |
| `: optional (fields)` | Zero or one row. A second row after ordering and bounds faults. |
| `: many (fields)` | Zero or more rows. |

A one-row body cannot use `each`, a condition, `limit`, `offset`, or a
lookup that could omit its case. A lookup keeps the case if all its
possibly missing bindings are declared optional fields or the line has
`otherwise none`. A field that can be missing needs `optional` in the
header and answers `null` when missing.

A nested row or list field has its own indented body and result shape.
Apply the same cardinality rules at that level. An optional nested row
needs an optional outer field. To omit the outer case when a lookup
misses, do that lookup in the outer body.

Place `order by`, `limit`, and `offset` at the end of their body. Give
sort keys in priority order. A key sorts ascending unless it says
`descending`. Ties preserve the original order. The result skips
`offset` rows, then takes up to `limit` rows; without `order by`, it
stops once it has that many, so later cases aren't evaluated. Use `limit
1` to select the first row of an optional view when several cases may
match.

### Views written in Rust

```text
view categoryPosts(category: Topics.Category) : many (post: Posting.Post)
  reads Topics, Posting
```

A view whose body is `reads` declares all input and field types. The app
implements its generated `CodeViews` method. The read handle exposes the
listed concept instances' queries and membership tests on the caller's
flow. Keep the method deterministic and bound its own walks.

On a handle, one-row queries return `Result<Row, NotFound>`. Propagate the
error with `?`. Optional and many queries return `Option` and `Vec`.
The view method returns `Result<…, NotFound>`. The program treats it as
reading all listed instances and includes the possible codes from their
one-row queries in its flow analysis.

## 8. Computations and constants

```text
computation labelFor(body: Posting.Body, at: Time) : (label: Topics.Name)

constant publicStates = [Published, Archived]
```

A computation declares a full signature with required output parts.
The app implements its generated `Computations` trait. A computation works
from its arguments and can use fixed configuration. Reads of concept
state belong in views.
When the signature contains an identity, including in a collection, the
generated method receives a `WireCx`. It can encode or decode the app's
identity text. A composition can use a membership test to filter decoded
identities before it uses them.

Constants name literals or lists of literals.

## 9. How a flow runs

A request that can call an action runs in a write flow. Its writes and
queued `after` runs are part of one transaction. A read-only request
reads committed state without a write transaction. The transport sends
the result after the flow returns.

When an action succeeds, the engine selects cases for all sibling `when`
reactions from the state right after the action. It then runs their
`then` sections in name order. Calls made by a reaction run their own
`when` reactions before it continues. This order lets a reaction select
cases before a sibling changes the state it reads.

The checker warns about reads in a `then` that depend on writes from a
sibling or its descendants. It also warns when a `where` reads a concept
written by a sibling and the reaction acts on that concept, and when a
later step reads a concept written by reactions from an earlier call on
the same path. Debug builds check conflicting writes by sibling reactions
and their descendants, such as assigning different values to the same
field or adding and removing the same member.

The checker rejects cycles through `when` and `after` triggers and
recursive declarative views. The build's flow tree shows the calls and
reactions each request can reach,
with separate entries for case selection, steps, and `after` flows. It
lists concept writes, reads by code views, possible client error codes
and their sources, and refusals that would fault a reaction. It also
shows repeated calls on distinct paths and client identities passed into
other concepts' actions without a membership proof.

A fault during execution rolls back the flow. A refusal handler cannot
recover a fault. A fault in a request is reported with a trace ID.

## Known gaps

- An optional request input accepts both omission and `null`. There is no
  form for a required key whose value may be `null`.
- A lookup with a fallback lookup uses branches. Allowing a lookup after
  `otherwise` is open.
