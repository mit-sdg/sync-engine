# How the checker works

A request can return an error code that appears only in a reaction.
To find those error codes, the checker follows each action call to
the reactions it can trigger.

## How does the reader use layout?

The reader (`composition::read`) groups lines before the checker
(`composition::check`) looks up names. This is `draft.composition`
from [Notebook](../README.md#notebook), the example app.

```text
request draft(name, body) at "/draft"               --  1
  author = authorFor(name) otherwise UnknownAuthor  --  2
  post = Posting.create(author, body)               --  3
  answer (post)                                     --  4
                                                    --  5
reaction PrepareDraft                               --  6
  when Posting.create() : (post)                    --  7
  then                                              --  8
    Publishing.draft(item: post)                    --  9
      on AlreadyKnown: fail DraftExists             -- 10
                                                    -- 11
view authorFor(name) : optional (author)            -- 12
  author = Accounting.user(name)                    -- 13
```

The `--` comments number every line, including blank lines.
Each variant has an italic name and starts from this file.
Replacement lines show their numbers in that variant. For example,
splitting line 3 puts the rest of the call on line 4. The next
variant uses the original numbering again.

A *declaration* starts at the left margin. Its indented lines form
its body. The request has three steps. The reaction has a trigger
(`when`) and steps (`then`). The view names a query result.

Outside double quotes, `--` starts a comment that runs to the end of
the line. The reader skips comments and blank lines. The first indent
that uses only spaces or only tabs sets the unit. With spaces,
the first indent sets the width of one level, here two spaces.
With tabs, one tab counts as one level. The reader reports an error
if you mix spaces and tabs, switch units or use other whitespace.

### When a line continues

A long call can span several lines. In *Split call*, these lines
replace line 3.

```text
  post = Posting.create(author,                     --  3
      body)                                         --  4
```

The open parenthesis keeps the call together. The reader joins the
lines with a space and keeps a map back to the input. The position
of `body` is line 4, column 7.

A *computation* declares a function the app implements in Rust.
The reader ignores the indentation of continuation lines, even before
it has a unit. These rules determine which lines it joins.

| Where the line breaks | What continues on the next line |
| --- | --- |
| Inside open `()` or `[]` | The rest of the expression or header. A new declaration at the left margin ends the unfinished line. |
| In a condition | Another condition starting with `and` or `or`. |
| After a lookup or check | An `otherwise` clause. |
| After a request header | An address starting with `at`. |
| After a view or computation header | A result starting with `:`. |

Line 10 is a *handler*. It says what to do if the action on line 9
refuses the call. A handler can start at any indentation, even at the
left margin. The reader attaches it to the preceding step. The checker
verifies that the action can refuse with that refusal code.

### What survives a syntax error

An editor needs positions in the rest of a file while a step is
incomplete. In *Unfinished step*, this line replaces line 3.

```text
  post =                                            --  3
```

A *naming line* gives a value a name with `=`. A *block opener* such
as `if` introduces indented steps. Here the naming line lacks a value.
The reader reports `Step` at the position just after `=`. A diagnostic's
stable name is its `Kind`. This page shows diagnostics as Rust's
`Display` prints them. The [tutorial](../README.md#check-the-mistake)
adds the file name and kind.

```text
3:9: error: This is not a step.
  Write a call, naming line, check, block opener, or request ending.
```

The reader skips the step and keeps the rest of the file,
including the answer. Passing this partial request to the checker
would leave `post` without a definition. Fix the syntax error before
checking the app.

## How does the checker find the type of `name`?

The request calls `authorFor` on line 2, before the view's declaration
on line 12. Neither header gives `name` a type. A *signature* lists
the inputs and result of an operation. Each named input or output is
a *part*. The checker can infer the type of `name` from the signature
of `Accounting.user` on line 13.

Each [instance](../README.md#what-the-checker-needs) in `Notebook.app`
uses the name of its concept. Posting owns a set called `Posts`.
A `Posting.Post` identifies one member of `Posting.Posts`.
The checker combines the signatures in the linked concept files with
the parameter types that Notebook supplies.

| Concept file | Signature | Effect in `draft.composition` |
| --- | --- | --- |
| [Accounting](../../../fixtures/concepts/examples/Accounting.concept) | `user(Name) : optional (User)` | The view takes a `Name` and can find one `Accounting.User` or none. |
| [Posting](../../../fixtures/concepts/examples/Posting.concept) | `create(Author, Body) : (Post)` | With `Author = Accounting.User`, the request must supply an `Accounting.User` and a `Body`. The result is a `Posting.Post`. |
| [Publishing](../../../fixtures/concepts/examples/Publishing.concept) | `draft(Item)` | With `Item = Posting.Post`, the reaction can pass the new post to `item`. The action has no output. |

The checker collects headers from all files before checking any body.
It gives each omitted type a variable. Line 2 links the request's
`name` to the view's `name`. Line 13 fixes both types. The checker
revisits the bodies until the types stop changing. From lines 13
and 3 it infers the request inputs `name: Name` and `body: Body`.

In *Separate view*, move lines 12 and 13 to a second file. Pass both
written compositions to `check` together. If you pass only the first,
the checker reports `UnknownCall` at `authorFor`.

```text
2:12: error: This callable does not exist.
  Use a declared action, query, view, or computation.
```

### Which names refer to the same value?

A *binding* gives a value a local name. The `post` on lines 3 and 4
uses one binding. The `post` on lines 7 and 9 uses another. Both name
the same new post because the reaction takes the action's output.

On line 3, `Posting.create(author, body)` supplies `author: author`
and `body: body` by shorthand. On line 7, `Posting.create() : (post)`
is a trigger. Empty parentheses bind none of the action's inputs.
The parentheses after the colon bind its output.

### Which names must be unique?

Each declaration starts a new scope. A *constant* names a literal or
a list of literals. Views, computations and constants share a namespace
across files. A local name cannot repeat any of those names or another
name in scope. Requests and reactions each have their own namespace.
The checker also compares [request addresses](reference.md#decode_text)
after decoding escapes, so `"/draft"` and `"\/draft"` conflict.

## What if the lookup finds no author?

When `Accounting.user` finds no user, the app needs two rules.
The view specifies whether to return a row. The request specifies
whether to continue.

A *case* holds the bindings for one possible row of a view or one
run of a reaction's steps. A *fact* selects or extends cases.
In `authorFor`, one case starts with `name`. The fact on line 13
adds `author` if `Accounting.user` finds a user. On a miss, the
view drops the case because the header requires the `author` field.
The `optional` before the parentheses lets the view return no row.

In *Optional field*, replace lines 12 and 13 with these lines.

```text
view authorFor(name) : (optional author)            -- 12
  author = Accounting.user(name)                    -- 13
```

Moving `optional` inside the parentheses makes the row required
and the field optional. When the name on the left of `=` matches
an optional output field, the view keeps the case on a miss.
Here that name is `author` on line 13.

Both variants pass checking. They differ in what the view returns
when `Accounting.user` finds no user.

| Variant | Result in the header | View result on a miss |
| --- | --- | --- |
| Original | `optional (author)` | No row. |
| *Optional field* | `(optional author)` | One row with `author` missing. |

In *Required author*, change the result on line 12 to `(author)`.
The checker rejects this variant. At the call on line 2, the header
promises a row with an author, so the checker reports
`UnexpectedOtherwise`. On line 13 it reports `TotalView` because
the fact can drop the only case.

```text
2:28: error: This value cannot be missing.
  Remove `otherwise` or use a lookup that may find nothing.
13:12: error: This line can change how many rows a total view returns.
  Use an `optional` or `many` result or move the line into a nested field.
```

### Using the result in a step

As an expression on line 2, a call with one output gives the value
of that field. A missing row or a missing field makes the value
missing. The request needs a present author to call `Posting.create`.
The suffix `otherwise UnknownAuthor` ends the request on a miss.

In *Explicit test*, these lines replace line 2.

```text
  author = authorFor(name) otherwise none           --  2
  if no author                                      --  3
    fail UnknownAuthor                              --  4
```

The first step keeps the possibly missing value. The branch where
`author` is missing ends in `fail`. Every path reaching `Posting.create`
has an author. Without the `if` and its body the checker reports
[`MissingArgument`](../README.md#check-the-mistake) at the call.

A condition can establish presence for the rest of the same test.
In *Membership test*, these lines replace line 2. `Accounting.Users`
is the set of registered users.

```text
  author = authorFor(name) otherwise none                                     --  2
  check exists author and author in Accounting.Users otherwise UnknownAuthor  --  3
```

With `and`, the app tests membership only if `exists author` is true.
With `or`, it evaluates the second condition only if the first is false.
For example, `no author or not author in Accounting.Users` tests
membership only when the author exists. After a branch the checker
keeps only what holds on every path that continues.

## Which errors reach the caller?

A *flow* groups work that commits or rolls back together. An action
that succeeds triggers its `when` reactions in the same flow. The
request waits for those reactions before its next step. In Notebook
this puts the call to `Publishing.draft` between lines 3 and 4.

`PrepareDraft` handles `AlreadyKnown` by failing with `DraftExists`.
That failure rolls back the flow, including the new post. The
[flow tree](../README.md#fix-the-request) lists `DraftExists` among
the request's error codes and points to line 10.

A handler applies only to its action's own refusals. A handler on
`Posting.create` cannot intercept a failure in `PrepareDraft`.
In *Unhandled refusal*, these lines replace lines 6 through 10.

```text
reaction PrepareDraft                               --  6
  when Posting.create() : (post)                    --  7
  then                                              --  8
    Publishing.draft(item: post)                    --  9
```

An unhandled refusal in a reaction causes a *fault*. Here the
`when` reaction shares the request's flow, so the app rolls back
the request and reports the fault to the caller with a trace ID.
The tree marks the fault under the action and drops `DraftExists`
from the request's error codes.

```text
          Publishing.draft writes Publishing [1:9:5]
            fault AlreadyKnown: Publishing.draft refusal at 1:9:5
    answer
  answers with errors
    BadInput: request input decoding
    UnknownAuthor: written at 1:2:38
```

In *Direct call*, replace lines 1 through 10 with this request.
The request calls `Publishing.draft` itself.

```text
request draft(name, body) at "/draft"               --  1
  author = authorFor(name) otherwise UnknownAuthor  --  2
  post = Posting.create(author, body)               --  3
  Publishing.draft(item: post)                      --  4
  answer (post)                                     --  5
```

Here an unhandled refusal ends the request with the refusal code.
The tree includes `AlreadyKnown` in the request's error codes.

```text
  answers with errors
    BadInput: request input decoding
    UnknownAuthor: written at 1:2:38
    AlreadyKnown: Publishing.draft refusal at 1:4:3
```

### Moving the reaction to a separate flow

In *Deferred draft*, replace line 7 with this trigger.

```text
  after Posting.create() : (post)                   --  7
```

The request commits the new post and a queued run of `PrepareDraft`
together. The app runs the reaction in a separate flow after commit.
With the handler on line 10, `AlreadyKnown` ends that run with
`DraftExists`. Without the handler, the refusal faults the run.
In either case the engine rolls back only the reaction's writes.
The post stays committed and the request's answer remains `(post)`.

The [engine](../../engine/src/application/after.rs) records a trace
for the failed run and uses another flow to archive the failure and
remove the queued run. If recording the failure cannot finish, the
run can stay pending.

For a fresh write, the
[HTTP writer](../../../notes/engine/07-http-transport.md#the-server-and-the-one-writer)
drains the queue before registering the reply for release. A run
that blocks the queue can prevent delivery of the reply.

The picture compares what an `AlreadyKnown` refusal rolls back.
Each box is one flow. The gray vertical line marks the commit of the
request's flow. The hollow circle marks the queued run, which starts
only after that commit. The orange bracket marks the work the engine
rolls back. The right column gives the request's result, not the time
the caller receives it. The lower part shows the case in which
recording the failure finishes.

![With when, one flow holds Posting.create, Publishing.draft and answer. It commits with the result post, or a refusal rolls back the whole flow, including the post, and the result is DraftExists. With after, the request's flow commits the post and the queued run with the result post. The queued run then calls Publishing.draft in its own flow. A refusal rolls back only that flow and ends the run with DraftExists, and a further flow archives the failure and removes the queued run.](images/when-and-after.svg)

Both kinds of trigger count when checking for cycles. In *Repeated
creation*, this reaction replaces lines 6 through 10.

```text
reaction PrepareDraft                               --  6
  after Posting.create(author, body)                --  7
  then Posting.create(author, body)                 --  8
```

Here the trigger binds both inputs, `author` and `body`, and omits
the output. A single step can follow `then` on the same line.
Each successful call would queue another run of the same reaction.
The checker reports `ReactionCycle` at the call that closes the cycle.

```text
8:8: error: Reaction cycle: PrepareDraft -> PrepareDraft (closed by `Posting.create`).
  Break a `when` or `after` edge in this cycle.
```

## When can a read depend on a reaction?

In `draft`, the reaction writes Publishing before the request answers.
[Publishing](../../../fixtures/concepts/examples/Publishing.concept)
defines `status(Item) : optional (Status)`, a query that looks up an
item's status. In *Read status*, replace line 4 with these steps to
return that status or fail with the error code `NoDraft` if it is absent.

```text
  status = Publishing.status(item: post) otherwise NoDraft  --  4
  answer (post, status)                                     --  5
```

`Posting.create` can set off `PrepareDraft`, which writes Publishing.
The checker reports an `EarlierReactionWrite` warning at the read
and returns the program.

```text
4:12: warning: `Publishing.status` reads `Publishing` after an earlier step can set off `PrepareDraft`, which writes it with `Publishing.draft`.
  Check that the read should see the effects of those reactions.
```

The checker compares the instances each step reads and writes.
It follows reads through views and writes through `when` reactions.
In a loop, it considers whether a write in one iteration can affect
a read in the next.

### What can sibling reactions see?

Reactions that share a `when` trigger are *siblings*. The app selects
cases for all siblings before it runs any of their steps. A reaction's
optional `where` section lists the facts that select its cases.

In *Second read*, insert this reaction between lines 11 and 12.
It calls Publishing's `resetDraft(Item)` action for a post that
lacks a status at selection time.

```text
reaction ReviewDraft                                       -- 12
  when Posting.create() : (post)                           -- 13
  where                                                    -- 14
    no Publishing.status(item: post)                       -- 15
  then                                                     -- 16
    status = Publishing.status(item: post) otherwise none  -- 17
    Publishing.resetDraft(item: post)                      -- 18
```

Suppose the new post has no status just after `Posting.create`.
`PrepareDraft` selects every new post, and the test on line 15
selects this one for `ReviewDraft`. Once selection ends, the app
runs the `then` sections in reaction name order. `PrepareDraft`
sets the status to `Draft` on line 9. `ReviewDraft` reads `Draft`
on line 17 and calls `resetDraft` on line 18.

The checker [compares instances](reference.md#warnings) even when
actions change different items. It reports `SiblingWhereRead`
only if both siblings can write directly to the instance that
`where` reads. Line 15 reads Publishing. `PrepareDraft` writes to
Publishing on line 9 and `ReviewDraft` writes to it on line 18.

For a read in `then`, the checker reports `SiblingThenRead` if a
sibling or one of its `when` descendants can write to the same
instance. Removing line 18 would clear the warning on line 15
and leave the one on line 17.

The picture shows *Second read* with time running down, one track
for each sibling. The right column shows the post's status. A blue
arrow writes it and an orange arrow reads it. Line 15 reads before
selection ends, and line 17 reads after line 9 writes.

![Both reactions are triggered by Posting.create on lines 7 and 13. Before selection ends, line 15 finds no status and selects the post for ReviewDraft, with the warning SiblingWhereRead. After selection ends, line 9 in PrepareDraft writes the status Draft. Line 17 in ReviewDraft then reads Draft, with the warning SiblingThenRead, and line 18 calls resetDraft, which writes Draft again.](images/sibling-order.svg)

With line 18 in place, the checker reports both warnings.

```text
15:8: warning: `Publishing.status` reads `Publishing` in `where` before its sibling `PrepareDraft` can write it with `Publishing.draft`.
  Check that acting on this case still makes sense after the sibling runs.
17:14: warning: `Publishing.status` reads `Publishing` in `then`; its sibling `PrepareDraft` writes it with `Publishing.draft`.
  Do not rely on the names of siblings to order reads and writes.
```

## When does a post need a membership check?

An *identity* refers to a member of a set or sequence. A caller can
keep a post's identity after someone deletes the post.
[Posting](../../../fixtures/concepts/examples/Posting.concept) declares
`edit(Post, Body)` to change the body of an existing post. In *Revise*,
replace lines 1 through 4 with this request.

```text
request revise(post, body)                          --  1
  Posting.edit(post, body)                          --  2
  answer (post)                                     --  3
```

Posting owns `Posts`, so the checker records a membership check for
the `post` input. It forms the refusal code from the input name by
capitalizing the first letter and appending `NotFound`. At run time
the generated app tests membership before calling `edit`. A missing
post causes a refusal with `PostNotFound`. The tree lists that
possibility even though the concept declares no refusal for `edit`.

```text
  answers with errors
    BadInput: request input decoding
    PostNotFound: generated by Posting.edit for post in Posting.Posts at 1:2:3
```

In *Guarded revision*, replace lines 1 through 4 with this request
to return the error code `Gone` for a missing post.

```text
request revise(post, body)                          --  1
  check post in Posting.Posts otherwise Gone        --  2
  Posting.edit(post, body)                          --  3
  answer (post)                                     --  4
```

Only a member of `Posting.Posts` can pass `check`. The checker keeps
the membership check on the call and omits `PostNotFound` from the
possible error codes.

```text
  answers with errors
    BadInput: request input decoding
    Gone: written at 1:2:41
```

A possible write to Posting invalidates the membership proof. For example, if
you repeat `Posting.edit(post, body)` immediately after the first call,
the checker lists `PostNotFound` for the second call without a warning.

### Passing an identity to a different instance

Posting accepts authors through a parameter. It does not own
`Accounting.Users`. In *Supplied author*, the caller sends the
identity directly. Replace lines 1 through 4 with this request.

```text
request draft(author, body)                         --  1
  post = Posting.create(author, body)               --  2
  answer (post)                                     --  3
```

The checker traces the caller's input to the action and adds this
note to the flow tree.

```text
  unchecked client identities
    author reaches Posting.create (author) without a test of Accounting.Users [1:2:10]
```

The note concerns membership in `Accounting.Users`. The checker
does not check who may act as that user. To require membership in
*Supplied author*, insert `check author in Accounting.Users otherwise UnknownAuthor`
before `Posting.create`. The checker then omits the note.

## Changing the checker

If you contribute to `composition`, use this map to locate the module
that owns each rule and the tests that exercise it.

| To change | Start here |
| --- | --- |
| Line continuations, indentation or positions | [Layout](../src/layout.rs), [source lines](../../source/src/layout.rs) and [layout tests](../tests/layout.rs) |
| Syntax or the structure of a declaration | [Grammar](../src/grammar/composition.pest), [conversion](../src/grammar.rs), [body reader](../src/reader.rs) and [written tests](../tests/written.rs) |
| Names, signatures or type inference | [Headers](../src/check/headers.rs), [concept catalog](../src/check/catalog.rs), [type matching](../src/check/types.rs) and [identity bounds](../src/check/types/identities.rs) |
| Which values are available on a path | [Environment](../src/check/env.rs), [conditions](../src/check/conditions.rs), [evaluation order](../src/evaluation.rs) and [calls](../src/check/calls.rs) |
| Missing values or request endings | [Facts](../src/check/facts.rs), [views](../src/check/views.rs), [steps](../src/check/steps.rs), [requests](../src/check/steps/requests.rs) and [checked tests](../tests/checked.rs) |
| Triggers, refusals and their effects | [Reaction bindings](../src/check/reactions.rs), [handlers](../src/check/steps/handlers.rs), [graph](../src/flow/graph.rs) and [error sources](../src/flow/errors.rs) |
| Membership proofs or client inputs | [Identity analysis](../src/flow/identity.rs) and [identity tests](../tests/identity.rs) |
| Order warnings or the flow tree | [Reads](../src/flow/reads.rs), [order](../src/flow/order.rs), [tree](../src/flow/tree.rs) and [flow tests](../tests/flow.rs) |
| Diagnostics | [Kinds and messages](../src/messages.rs) and [snapshot tests](../tests/messages.rs) |

### Why does the checker repeat its work?

A later declaration can settle a type an earlier declaration needs.
One [pass](../src/check.rs) checks every declaration body in order.
The checker tracks types in a table of [nodes](../src/check/types.rs).
A node can hold a known type, an unresolved variable or a link to
another node.

At the start of each pass the checker records the length of the table.
Updating a node that existed at the start requires another pass.
The checker can add temporary nodes for expressions without repeating
the pass.

The checker lets calls constrain literals before choosing default
types. For example, a string literal passed as `body` to `Posting.create`
takes type `Body`. An unconstrained string literal defaults to `Text`.
Once the types stop changing, the checker assigns defaults and repeats
the passes, solving literals after each pass. It keeps the last pass's
body diagnostics and adds the header diagnostics.

To [build the checked program](../src/check/finish.rs), the checker
follows links and gives equal types one entry in the program's type
table. If you add an expression form, check both the
[read-only traversal](../src/flow/walk.rs) that finds calls and the
[mutable traversal](../src/flow/walk/mutable.rs) that rewrites type
identifiers.

### When the checker analyzes flows

The checker looks for recursive views even if it finds other errors.
If no errors remain, it builds the [trigger graph](reference.md#triggergraph-and-flow_tree)
that links actions to reactions. The checker visits each reaction's
descendants first so it can include their writes and failures when
it summarizes the reaction.

A trigger cycle stops [flow analysis](../src/flow.rs). The checker
can still warn about conditions that can raise a generated error.
Without a cycle it uses membership proofs to remove impossible
generated errors before collecting request errors and rendering the
tree.
