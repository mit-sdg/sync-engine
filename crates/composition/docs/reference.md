# `composition` API reference

Use `composition::read` for syntax and source positions in one file.
Use `composition::check` for resolved names, types and possible calls
across an app. Both functions return owned data and do no file I/O.

## Notebook

The [Notebook tutorial](../README.md#check-notebook) passes one
written composition to `check`. Line numbers and identifiers refer
to this `draft.composition` file. Each variant has an italic name
and starts from this file. The `--` comments show the line numbers
in each variant, including any lines it adds.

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

## `read` and `Reading`

Pass the complete text of one file to the [reader](../src/lib.rs).

```rust
pub fn read(text: &str) -> Reading
```

`Reading.composition` holds a `written::Composition` even on error.
Its `declarations` vector contains the declarations the reader
recognized, in source order. `Reading.diagnostics` holds a
`Vec<Diagnostic>` in line and column order. Each diagnostic describes
a problem at one position. Its [`Kind`](../src/messages.rs) gives
the stable name of the problem.

The reader skips a declaration if it cannot read the header. If it
cannot read a step, it skips that step and its nested body. These
variants show which messages go with each kind and what the reader
keeps.

| Variant | Replacement | Kind and message from `read` | Contents of `declarations` |
| --- | --- | --- | --- |
| *Open header* | Line 1 reads `request draft(name, body` | `Declaration` at 1:21. This is not a composition declaration. | The reaction and view |
| *Unfinished step* | Line 3 reads `  post =` | [`Step`](how-it-checks.md#what-survives-a-syntax-error) at 3:9. This is not a step. | All three declarations. The request keeps only lines 2 and 4 as steps. |
| *Missing author* | Line 2 reads `  author = authorFor(name)` | None | All three declarations with all their steps. [Checking](#check-and-checking) reports two errors. |

The reader allows up to 48 open parentheses and brackets combined.
It reports `Nesting` (“This composition is nested too deeply.”) at
the 49th. A line at indentation depth 48 or greater cannot open a
body. The reader reports `Nesting` and skips that body. Depth starts
at zero at the left margin.

### Positions and written names

`Position.line` and `Position.column` start at 1. Columns count
Unicode scalar values, including indentation. The reader skips an
initial byte order mark. A continuation keeps positions on its
[original line](how-it-checks.md#when-a-line-continues).

In the [written types](../src/written.rs), `Located<T>` pairs a
`value` with its starting position `at`. A `Name` is a
`Located<String>`. The written types omit comments, whitespace
between tokens and end positions. Keep the input if you need them.

`written::Declaration` is a `Located<Form>`. In `draft.composition`,
`declarations[0].at` points to `request` at 1:1. Its `Form::Request`
holds a name at 1:9 and an address at 1:30, the opening quote.

### `decode_text`

`decode_text` decodes escape sequences in a quoted string.

```rust
pub fn decode_text(text: &str) -> String
```

Pass the text without quotes and with escapes intact.
`written::Request.address` and both written and checked `Literal::Text`
values store this spelling.

The decoder replaces `\n`, `\t` and `\r` with a newline, tab and
carriage return. For other escapes it keeps the character after
the backslash. It keeps a final backslash with no following character.

The checker decodes request addresses and checks them for uniqueness.
If the address is absent, the checker uses the request name as
written, with no leading slash. These alternatives for line 1 show
the default and two spellings of the same address.

| Header suffix | Written address | Checked address |
| --- | --- | --- |
| Omitted | `None` | `draft` |
| `at "/draft"` | `Some` with `/draft` | `/draft` |
| `at "\/draft"` | `Some` with `\/draft` | `/draft` |

## `check` and `Checking`

Pass only files and concept schemas that their readers accepted
without errors. The [checker](../src/check.rs) takes the checked app
from [`app::read`](../../app/README.md) and the same map of
[schemas](../../concept/docs/reference.md#schemaschema) keyed by
concept name.

```rust
pub fn check(
    files: &[written::Composition],
    app: &app::App,
    concepts: &HashMap<String, concept::schema::Schema>,
) -> Checking
```

`Checking.diagnostics` holds a `Vec<CheckDiagnostic>` in file and
position order. Each `CheckDiagnostic` pairs a diagnostic with its
[`file` index](#diagnostics-and-file-numbers). The checker takes no
file names. Keep your own list in the order of `files` to map each
index back to a name.

`Checking.composition` is `None` on any checking error, including
a recursive view or a reaction cycle. With no errors it holds
`Some(checked::Composition)`, even with warnings.

In [*Missing author*](../README.md#check-the-mistake), the checker reports
`MissingOtherwise` at 2:12 and `MissingArgument` at 3:25. Both
diagnostics have `file == 0`. The checker returns no program.

### Declarations and identifiers

A *constant* names a literal or a list of literals. A *computation*
declares a function the app implements in Rust. Its *signature* lists
the inputs and result. Each named input or output is a *part*.

The [checked program](../src/checked.rs) stores declarations in file
order, then source order within each file. Each `Declaration` has
a name, a `Site` (file index and position) and a `checked::Body`
containing the checked request, reaction, view, computation or constant.

A *binding* gives a value a local name. A `Local` stores the binding's
identifier, name and value description. The checker numbers bindings
from 0 across the program. In `draft`, `name`, `body` and `author`
take numbers 0 through 2. The request binds `post` next, then the
reaction binds its own `post`.

Use these identifiers only within the program that produced them.

| Identifier | How to follow it | Notebook |
| --- | --- | --- |
| `DeclarationId(i)` | Read `program.declarations[i]`. | The call on line 2 targets `DeclarationId(2)`, the view `authorFor`. |
| `BindingId(i)` | Match the identifier to `Local.id` in the declaring body. | The request binds `post` as `BindingId(3)`. The reaction binds it as `BindingId(4)`. |
| `TypeId(i)` | Read `program.types[i]`. | Both bindings of `post` use `TypeId(2)`. |

## `Value` and `Type`

A `checked::Value` describes an expression or binding. Its `ty`
is a `TypeId` that points to a `checked::Type` in `program.types`.
The variant `Type::Value(String)` stores a type name such as `Name`
or `Body`.

`checked::Value.presence` is `Present` if the value must exist or
`MaybeMissing` if it can be absent. A *row* is one record of named
fields. Each `Field` pairs a name with a `checked::Value`. Look up a
field's type through `Field.value.ty` and a local binding's type
through `Local.value.ty`.

`Request.answer` is an `Option<checked::Value>`. In Notebook, line 4
gives `Some` with the type and presence of the answer row.

A sequence (`seq`) is an ordered collection. An *identity* refers
to a member of a set or sequence. The picture shows all six entries in
Notebook's `program.types`. Follow the two `post` bindings and the
answer's `Present` field to the same identity type at index 2.
Entries 0 and 1 describe the inputs `Name` and `Body`. Entry 3 is
the answer row, 4 is `Accounting.User` and 5 is `Unit` because
`Publishing.draft` has no output.

![The answer of declarations[0] has ty TypeId(3), a row whose field post has value.ty TypeId(2) and value.presence Present. The post locals BindingId(3) in draft and BindingId(4) in PrepareDraft also have value.ty TypeId(2). All three lead to entry 2, the identity with instance Posting, member Post and set Posts.](images/type-links.svg)

A *classification* is a field type with a fixed list of possible
values. Use the `checked::Type` variant at `program.types[value.ty.0]`
to distinguish classifications, identities and other types.

| `Type` | Contents |
| --- | --- |
| `Type::Value(String)` | An app-wide type name such as `Name` or `Body`. The concept implementation supplies its Rust representation. |
| `Type::Scalar` | An intrinsic `Flag`, `Instant`, `Number` or `Text`. A literal can take a named value type from context. |
| `Type::Identity` | A vector of allowed origins. Each `Identity` records the owning instance, member type and set name. A parameter can allow several origins. |
| `Type::Classification` | The concept name and classification name, such as `Publishing` and `Status`. |
| `Type::List` | An element `checked::Value` and a `ListOrder`. A set uses `Set`, a seq uses `Sequence`. Many-row results, list literals and comprehensions use `Rows`. |
| `Type::Row` | Named fields and a `RowSource`. Action results with several fields use `Action`. Other rows use `Fields`. |
| `Type::Unit` | No output, as in the call to `Publishing.draft` on line 9. |

`program.ordering` lists uses that require an ordered type. Each
`Ordering` records the site and type identifier for an ordered
comparison, `min`, `max` or a sort key. Notebook's list is empty.

## `Request` and `Input`

The [reader](../src/written.rs) and [checker](../src/checked/body.rs)
keep request inputs in header order. `written::Input.parameter`
holds a `Parameter` with the input name. Its `presence` is `Required`
unless the author writes `optional`. Its `kind` holds the written type
or `None` for inference.

In *Default body*, replace lines 1 through 4 with these declarations.
The caller can omit `body`. The request uses `blank` in that case and
calls the input `text` in its steps.

```text
constant blank = "Untitled"                                  --  1
computation trim(body: Body) : (clean: Body)                 --  2
request write(name, body: Body = blank as text) at "/draft"  --  3
  author = authorFor(name) otherwise UnknownAuthor           --  4
  post = Posting.create(author, body: trim(text))            --  5
  answer (post)                                              --  6
```

`written::Input.local` records an explicit alias. `checked::Input.local`
always holds the binding used in the body. Compare the two inputs
of `write` to see which name the caller supplies.

| Header input | `written::Input.local` | `checked::Input.part` | `checked::Input.local.name` |
| --- | --- | --- | --- |
| `name` | `None` | `name` | `name` |
| `body: Body = blank as text` | `Some` with `text` | `body` | `text` |

`written::Input.default` holds the expression after `=`, if any.
`checked::Input.default` holds the checked expression for an absent
key. Here it refers to `blank` by declaration identifier. Only
`optional` makes the input binding `MaybeMissing`.

`Body` in the input is the concept's name for the type of post text.
The Rust enum `checked::Body` stores declaration bodies.
`checked::Body::Constant` holds the checked expression for `blank`.
`checked::Body::Computation` holds the signature of `trim`.
Computations require types on all parts and a one-row result with
required fields.

### Answers and writes

`Request.answer` holds the successful answer's `Value`. It is
`None` when every path rejects the request. An empty `answer ()`
gives `Some` with a row of zero fields. All success paths must
agree on field names and types. Use `none` for a missing field
instead of omitting its name. The checker keeps the first answer's
field order. A field that can be missing on any success path has
presence `MaybeMissing`.

`Request.writes` is true if the request can call an action.
`Request.errors` lists the [possible error codes](#error-sources)
and their sources. A request must end on every path. An `answer`
succeeds. A `fail` rolls back writes. A `commit error` keeps the
writes so far and returns an error code.

In *Keep the post*, replace lines 1 through 10 with this request.
If `Publishing.draft` refuses with `AlreadyKnown`, the app keeps
the new post and returns `DraftExists`.

```text
request draft(name, body) at "/draft"               --  1
  author = authorFor(name) otherwise UnknownAuthor  --  2
  post = Posting.create(author, body)               --  3
  Publishing.draft(item: post)                      --  4
    on AlreadyKnown: commit error DraftExists       --  5
  answer (post)                                     --  6
```

## Expressions and calls

A [written expression](../src/written/expression.rs) keeps the
spelling and position of a name. A [checked expression](../src/checked/expression.rs)
records the site, value description and operation in `Expr.site`,
`Expr.value` and `Expr.form`.

`Expression::Call` holds an `Invocation`. Its `target` identifies
the operation. `Target::Action` and `Target::Query` hold a
`ConceptCall` with the instance and operation names. `Target::View`
and `Target::Computation` hold a `DeclarationId`. A constant reference
uses `Expression::Constant` with a `DeclarationId`.

The checker resolves list operations such as `first` and `count`
to `Expression::Aggregate` when no global declaration takes the
name. It removes grouping parentheses. A field selection keeps the
base expression and a path of checked fields in `Expression::Fields`.

### Arguments and signatures

`Invocation.signature.inputs` lists all input fields in signature
order. `Invocation.arguments` lists only the supplied arguments,
in source order. Match `Argument.part` to the input field's name.
An omitted optional input receives a missing value.

The written argument form determines how the checker chooses a
part. A single-input call can omit the label even when the
argument has a different name. These alternatives all pass the
reaction's `post` binding to `item` on line 9.

| Call | `written::ArgumentForm` | Checked `part` |
| --- | --- | --- |
| `Publishing.draft(item: post)` | `Labelled` | `item` |
| `Publishing.draft(post)` | `Shorthand` | `item` |
| `Publishing.draft((post))` | `Unlabelled` | `item` |

For several inputs, shorthand uses the name or the last field of
a field selection. Select fields from a multi-part action result
before passing them to a call or returning them in an answer.

### Result shape

A *case* holds the bindings for one possible row of a view or one
run of a reaction's steps. A view without a result annotation reports
whether any case matches. Its `Signature.result` is
`ResultShape::Predicate`.

`ResultShape::Row` stores the fields and the `RowCount` (`One`,
`Optional` or `Many`). The count applies to rows. Each field has
its own presence.

In *Find author*, replace lines 1 through 4 with this request.

```text
request find(name)                                  --  1
  answer (result: authorFor(name))                  --  2
```

The answer row is `Present`. Its field `result` holds the row from
`authorFor` and is `MaybeMissing`. Within that row, `author` is
`Present`. If the lookup misses, the caller still gets the outer
row with `result` missing.

In the original request on line 2, the same call gives a possibly
missing `Accounting.User`. The checker uses the position of the
call to choose between these shapes.

- In an ordinary expression, one result field gives its value.
  Several fields give a row. `Many` wraps the result in a list.
- A view call used directly as an answer or as a named answer field
  keeps the row's field names, even with one field. A query in those
  positions still gives the value for one field.

In *Direct answer*, replace lines 1 through 4 with this request.
It omits the outer row and its `result` field from *Find author*.

```text
request find(name)                                  --  1
  answer authorFor(name)                            --  2
```

The view's `MaybeMissing` row now supplies the whole answer.
The checker requires a `Present` answer and reports `AnswerLookup`.

```text
2:3: error: A possibly missing call cannot be answered directly.
  Name the lookup first and say what happens with `otherwise`.
```

## Steps, facts and missing values

A *step* runs in a request or the `then` section of a reaction.
A *fact* selects or extends cases in a view or the `where` section
of a reaction. For example, the fact on line 13 adds `author` to
the case that starts with `name`. If the lookup misses, the view
drops the case and returns no row.

`Step.form` distinguishes calls, bindings, checks, branches, loops
and endings. A branch's `Test::Lookup` binds a present local inside
the branch. Its optional filter can use that local. A loop's
`Each` stores the local, list and optional filter. A fact can
bind values, select a case per element with `each`, or test a
condition.

### `Bind` and `Projection`

A naming step or fact assigns a name with `=`. The `Bind` struct
stores the expression in `Bind.value`. `Bind.pattern` lists the
projections that supply local bindings. `Projection.field` is `None`
for the whole value. A row pattern selects fields in signature order.

Inspect both `Bind.missing` and `Projection.missing`. The first
applies to the expression as a whole, the second to one binding.
`Keep` retains the value, `SkipCase` drops the case on a miss and
`Fail` ends the request with the given error code. The entries for
lines 13 and 2 show where the app turns a missing row into an error.

| Binding | `Bind.missing` | `pattern[0].missing` | Local presence |
| --- | --- | --- | --- |
| Line 13, view fact | `Keep` | `SkipCase` | `Present` |
| Line 2, request step | `Fail("UnknownAuthor")` | `Keep` | `Present` |
| Line 2 with `otherwise none` and the [explicit test](how-it-checks.md#using-the-result-in-a-step) | `Keep` | `Keep` | `MaybeMissing` |

For a naming step with a possibly missing call or field selection,
omitting `otherwise` causes [`MissingOtherwise`](../README.md#check-the-mistake).
The checker treats an aggregate such as `first` separately.

[Posting](../../../fixtures/concepts/examples/Posting.concept)
declares `posts() : many (Post, Author, Body)`. The query returns
one row per post. In *First post*, this request replaces lines 1
through 4.

```text
request recent()                                    --  1
  post = first(Posting.posts())                     --  2
  answer (post)                                     --  3
```

`first` can miss on an empty list. The checker accepts the step
with `Bind.missing` set to `Keep`. The local `post` holds a
possibly missing row.

### `Invocation.skip_on_missing`

In a fact or filter, a possibly missing argument for a required
input puts the part name in `skip_on_missing`. If the argument is
missing, the app skips the call. A skipped `many` call gives an
empty list. Other skipped calls give a missing value.

In *Optional name*, replace lines 12 and 13 with this view. The
query requires a name, so its `skip_on_missing` contains `name`.

```text
view authorFor(optional name: Name) : optional (author)  -- 12
  author = Accounting.user(name)                         -- 13
```

## Views

`View.signature` describes the inputs and result. `View.inputs`
holds the local bindings for the inputs. `View.errors` lists
possible errors from reads, including calls to other views.

### `ViewBody::Facts`

In *Posts by author*, insert this view before line 12. It returns
no row for an unknown name. For a known author it returns one row
with the author and a nested list of up to ten posts, in descending
order by body.

```text
view byAuthor(name) : optional (author, posts)      -- 12
  author = authorFor(name)                          -- 13
  posts : many (post, body)                         -- 14
    each entry in Posting.posts()                   -- 15
    entry.author is author                          -- 16
    include post, body from entry                   -- 17
    order by body descending                        -- 18
    limit 10                                        -- 19
    offset 0                                        -- 20
```

`each` selects a case for each row of `Posting.posts()`.
`entry.author is author` keeps matching cases. `include` selects the
`post` and `body` fields by name from each matching row. The checker
stores these selections in `Bind.pattern`. When `include` reads a call
directly, the checker keeps its field names even for one field.

`order by` sorts the nested rows. `offset 0` skips none and `limit 10`
takes at most ten. The `posts` list can be empty.

The checker stores a `ViewRows` for each level of the result.
`ViewRows.result` describes the rows at that level.
`ViewRows.fields` lists the binding identifiers in result field
order. `ViewRows.lines` holds facts and nested fields in source order.
A `ViewLine::Nested` has a local for the whole field and its own
`ViewRows`.

The reader keeps the final clauses as lines. The checker moves
them to `order_by`, `limit` and `offset` on the enclosing
`ViewRows`. Only the nested rows have these clauses here. A sort
key defaults to `Ascending`. The `body` key has direction
`Descending` and adds an `Ordering` for `Body`.

### `ViewBody::Code`

A view with a `reads` body names the instances its Rust implementation
can read. The reader requires explicit types for all inputs and
result fields. The checker rejects unknown and repeated instances.

In *Draft list*, append this declaration after line 13.

```text
view drafts(author: Accounting.User) : many (post: Posting.Post)  -- 14
  reads Posting, Publishing                                       -- 15
```

`written::ViewBody::Reads` keeps the names and positions.
`checked::ViewBody::Code` stores the instance names in order.
The checker includes possible membership errors from every
required one-row query on those instances. For example,
[Posting](../../../fixtures/concepts/examples/Posting.concept)
declares `bodyOf(Post) : (Body)`. That query requires one row and
raises `PostNotFound` for a missing post. The checker includes this
error code in `View.errors` even without a call in the view text.

## Reactions and handlers

`written::Reaction.trigger` can be `None` after a syntax error.
A checked `Reaction` has a `Trigger`, a `locals` vector of trigger
bindings, facts in `where_` and steps in `then`. An omitted `where`
gives an empty vector.

A *flow* groups work that commits or rolls back together.
With `Trigger::When`, the app runs the reaction in the successful
action's flow before the next step. With `Trigger::After`, the app
queues the run in that flow and executes it in a separate flow after
commit.

`Trigger::Started` represents `when started`. The app runs startup
reactions in name order before serving requests. In *Editor account*,
append this declaration after line 13.
[Accounting](../../../fixtures/concepts/examples/Accounting.concept)
declares `register(Name) : (User)`. The reaction ignores the refusal
code `DuplicateName` if the name already exists.

```text
reaction RegisterEditor                             -- 14
  when started                                      -- 15
  then                                              -- 16
    Accounting.register("editor")                   -- 17
      on DuplicateName: ignore                      -- 18
```

### Trigger parts

`ActionTrigger.inputs` and `outputs` list the parts the reaction
binds. In the written form, `outputs` is `None` without an output
clause and `Some` with an empty vector for `: ()`. Both give
an empty checked output vector.

A checked `TriggerPart` maps a part name to a binding identifier.
On line 7, `inputs` is empty. The one output maps `post` to the
reaction's local `post`. Triggers joined by `or` must bind the same
local names with matching types and presence. The checker uses the
first trigger's binding identifiers for all alternatives.

### Refusal handlers

A handler specifies how to respond to an action's refusal.
`Step.handlers` lists handlers in source order. The step must be a
standalone call or a naming step and contain exactly one action call.
A refusal code can appear once per step. The checker accepts the
action's declared refusals and its generated membership refusal codes.

The fields of the checked `Handler` on line 10 distinguish the
step's action from the response to its refusal.

| Field | Notebook value |
| --- | --- |
| `site` | File index 0, line 10, column 7 at `on` |
| `call` | File index 0, line 9, column 5 at `Publishing.draft` |
| `code` | `AlreadyKnown` |
| `action` | `HandlerAction::Fail("DraftExists")` |

With `HandlerAction::Ignore`, the continuing path must leave the
step's outputs unused. `HandlerAction::Bind` carries a
[`Bind`](#bind-and-projection) that supplies replacement values
with the same names and types.
The checker reuses the original output binding identifiers.
Only requests allow `HandlerAction::CommitError`.

## Error sources

A diagnostic reports a problem in the composition. An `ErrorSource`
describes an error that the generated app can raise. Each source
has a `code`, a `site` and an `origin`. Different sources can share
an error code.

Use `ErrorOrigin` to locate the operation or text behind an error code.

| Origin | Meaning of `site` |
| --- | --- |
| `BadInput` | The request name. Every request includes this source for input decoding. |
| `Written` | The error code in `fail` or `otherwise`, including `DraftExists` at 10:29. |
| `CommitError` | The error code following `commit error`. |
| `Refusal` | A call to an action that declares this refusal. The origin holds the `ConceptCall`. |
| `NotFound` | A call with a generated membership error, or an instance name in a code view's `reads` clause. The origin holds the call, part name and identity. |

`Invocation.errors` excludes refusals caught by handlers. For a view
call, follow its declaration identifier to `View.errors`.
`Request.errors` includes direct sources and errors from views, then
explicit failures reachable through `when` reactions. Unhandled
refusals and unhandled membership errors in reactions cause faults
that abort the flow. The request excludes these faults and
failures in separate `after` flows.

### Membership checks

`Invocation.membership_checks` lists checks for inputs from a set
or seq the called instance owns. Each `MemberCheck` names the part,
identity and generated error code. The checker capitalizes the first
letter of the input name and appends `NotFound`. For `post` this gives
`PostNotFound`. A parameter such as Publishing's `Item` adds no
check for the supplying instance.

A missing member produces different results by operation. Use
this table to interpret a check with no corresponding error source.

| Operation | Missing member |
| --- | --- |
| Action | Refuses with the generated refusal code. |
| Required one-row query | Raises the generated error code in the caller's context. |
| Optional query | Returns no row. |
| Many-row query | Returns an empty list. |

The checker retains the checks even when it can omit a generated
error source. It omits the source for an omitted argument, a
literal `none` or a [proven member](how-it-checks.md#when-does-a-post-need-a-membership-check).
If the action declares a refusal with the same code, the checker keeps
that refusal as a separate error source.

## `TriggerGraph` and `flow_tree`

Use [`program.graph`](../src/checked/graph.rs) to follow calls
from a body to actions and from an action to reactions. These
lists preserve different orders.

| Field | Order and contents |
| --- | --- |
| `bodies` | One `BodyCalls` per request or reaction in declaration order. Its `calls` lists direct action sites in evaluation order, including alternatives. |
| `actions` | One `ActionTriggers` per instance action in app and schema order, including unused actions. Its `when` and `after` lists hold reaction identifiers in name order. |
| `started` | Startup reaction identifiers in name order. |

A `DeclarationId` indexes `program.declarations`. The `bodies` list
omits views, computations and constants. To follow the call on
line 3 in Notebook, start with the request's identifier.

1. In `bodies`, find the entry where `BodyCalls.declaration` equals
   `DeclarationId(0)` for `draft`. Its `calls` list has one `ActionSite`
   for `Posting.create`.
2. In `actions`, match `ActionTriggers.action` to `ActionSite.action`
   by instance and action name. The `when` list contains
   `DeclarationId(1)`, which identifies `PrepareDraft` in
   `program.declarations`.
3. Return to `bodies` and find the entry where
   `BodyCalls.declaration` equals `DeclarationId(1)`.
   Its `calls` list contains the call to `Publishing.draft` on line 9.

`program.flow_tree` is deterministic text for review. It starts
with a generated header and lists requests in declaration order.
Each `writes` line lists the instances that body can write directly.
The tree separates selection from execution, lists possible request
errors and shows deferred reactions under `after commit`. Repeated
paths can come from mutually exclusive branches. Startup reactions
have no request entry. See the [flow tree walkthrough](../README.md#read-the-flow-tree).

## Diagnostics and file numbers

Match on [`Kind`](../src/messages.rs) for a stable identifier.
`Diagnostic` aliases [`source::Diagnostic<Kind>`](../../source/src/diagnostic.rs).
It stores `kind`, `severity`, `at`, `message` and an optional `hint`.
`Display` prints line, column, severity and message. A hint follows
on a new line indented two spaces.

`CheckDiagnostic.file` and `Site.file` start at 0. The flow tree prints
`file:line:column` with all numbers starting at 1. The call to
`Posting.create` in file 0 at line 3, column 10 prints as `1:3:10`.

### Warnings

These kinds have `Severity::Warning`. All other composition
diagnostics have `Severity::Error`. The checker compares reads
and writes by instance. Siblings share a `when` trigger or run
at startup.

| Kind | When the checker warns | Example message |
| --- | --- | --- |
| `SkippedManyCall` | A missing argument for a required input can skip a many-row call. | This many-row call can be skipped if a required argument is missing: author. |
| `ConditionNotFound` | A query or view in a condition can raise a generated membership error. | `Posting.bodyOf` can raise `PostNotFound` in this condition. |
| `SiblingThenRead` | A reaction's steps read an instance a sibling or its `when` descendants can write. | [*Second read*, line 17](how-it-checks.md#what-can-sibling-reactions-see) |
| `SiblingWhereRead` | A reaction selects cases by reading an instance that both it and a sibling can write directly. | [*Second read*, line 15](how-it-checks.md#what-can-sibling-reactions-see) |
| `EarlierReactionWrite` | A step reads an instance that a reaction to an earlier call can write on a continuing path. | [*Read status*, line 4](how-it-checks.md#when-can-a-read-depend-on-a-reaction) |

[Unchecked client identities](how-it-checks.md#passing-an-identity-to-a-different-instance)
appear in the flow tree. They have no diagnostic kind.
