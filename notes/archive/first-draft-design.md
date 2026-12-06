> **Superseded.** This is the first full design draft, written on 2026-12-04 before the design was restarted piece by piece. It predates every SSF decision (it invents its own `.concept` syntax) and is kept only for reference. The current design is in `notes/ssf/`, and the next engine steps are in `notes/engine/roadmap.md`.

# sync-engine in Rust: design

This document records the design of a new, native implementation of
sync-engine. It replaces the TypeScript engine's architecture rather than
porting it: concepts are specified in Markdown with their state in Simple State
Form and implemented in Rust, compositions are written in a small declarative
language, every flow is a serializable transaction over one engine-owned store,
and every read the application can perform is planned once, when the
application loads.

The priorities, in order:

1. **Anything must be buildable.** No application that the TypeScript engine
   can express may become impossible. Expressiveness is a requirement, not a
   goal to trade away.
2. **Performance.** Within that requirement, the design chooses the faster
   option, and measures it.
3. **A minimal core.** Each mechanism must earn its place; features that exist
   only to work around the TypeScript host are dropped.

The reader is assumed to know concept design and the current engine's
vocabulary: concepts, actions, queries, refusals, reactions, flows, views,
formers, and endpoints.

## What changes, and why

The TypeScript engine treats every concept as an opaque object. A query is a
method call that returns rows, so the engine cannot see what a query reads,
cannot join two queries, and cannot tell which cached reads an action
invalidates. Nested formers such as the message board's `Board` therefore issue
one query per parent row, and the `batched` registration option asks the concept
author to write the batched form by hand. Each concept also keeps its own store,
so the engine cannot make a flow atomic: the semantics reference spends whole
sections on what a partially failed flow records and on decisions that must not
race, because a reaction's `where` is an observation rather than a guard.

The new design removes the cause instead of the symptoms. The engine owns all
mutable concept state, as relations. Concept code is still arbitrary Rust, and
a concept can still only touch its own relations, but the engine now sees every
read and write. That one change makes three things possible:

- **Transactions.** A flow reads and writes through one transaction, so it is
  serializable and either commits entirely or leaves no trace.
- **Query optimization across concepts.** A concept query that is declared as a
  relational pattern can be inlined into the reaction, view, or former that
  uses it, joined with other concepts' queries, and executed with indexes the
  engine chose.
- **Precise invalidation.** A commit knows exactly which rows it changed, which
  is the basis for caches and, later, live subscriptions that update from
  changes instead of re-running reads.

Modularity is preserved where concept design needs it: in the source. A concept
names only its own relations, and the Rust type system rejects code that
touches another concept's state. Only compositions, and the optimizer working on
their behalf, see across concept boundaries.

## Vocabulary

| Term | Meaning in this design |
| --- | --- |
| Concept | A self-contained unit of state and behavior: a Markdown specification plus a Rust implementation. |
| Specification | The concept's Markdown document: Purpose, Principle, Types, State, Actions, and Queries. The engine executes its formal parts. |
| SSF | Simple State Form, the notation of the State section. It is the concept's storage schema. |
| Relation | Stored rows the engine derives from an SSF declaration. All mutable concept state is relations. |
| Action | A Rust function that reads and writes the concept's relations through a transaction handle, and returns a result or a refusal. |
| Transparent query | A query declared as a relational pattern over the concept's relations. The optimizer can inline it. |
| Opaque query | A query implemented in Rust over the concept's relations. The engine sees only its signature and calls it in batches. |
| Function | A pure Rust function owned by a concept or by a function library. It reads no state. |
| Function library | A crate of pure functions that compositions can call and concepts cannot. |
| Derived index | A Rust data structure, such as a search index, that the engine maintains from a concept's committed changes. |
| Driver | A Rust task owned by a concept that performs external input and output after commit and reports back through the concept's actions. |
| Flow | One causal tree of actions started by one outside input, such as an HTTP request, a driver report, or a timer. |
| Reaction | A rule: when an action occurrence matches, read state, then ask actions. |
| View | A named, reusable read with inputs and outputs. |
| Former | A named read that produces a nested record, such as an HTTP response body. |
| Endpoint | A reaction triggered by an HTTP request, whose steps end in a response. |

## Concepts

A concept is written in two halves. The **specification** is the Markdown
document concept designers already write: Purpose, Principle, Types, State in
Simple State Form (SSF), Actions, and Queries. It is the concept's readable,
writable source of truth, and the engine reads its formal parts directly. The
**implementation** is Rust and supplies what the specification does not
define: action bodies, opaque queries, functions, derived indexes, and drivers.

The specification is not documentation beside the code; the engine executes
it. State declarations become the concept's storage, query bodies become
plans, and signatures and refusal codes become generated Rust types that the
implementation must satisfy. Nothing needs to be cross-checked after the fact,
because the Rust cannot be written against anything else. The checker and the
editor read specifications without compiling Rust, which keeps checking
compositions fast.

````markdown
# Sessioning

## Purpose

Tie requests to the subject that started a session, until it ends or expires.

## Principle

After a session starts for Ari, asking for its current subject answers Ari
until the session ends or thirty minutes pass; afterwards the same question is
refused.

## Types

```types
external Subject
  The identity a session speaks for.
```

## State

```state
a set of Sessions with
  a Subject
  an expiresAt DateTime
```

## Actions

```actions
start (subject: Subject) : returns (session: Session, expiresAt: DateTime)
  where true
  then
    add a new session for subject expiring thirty minutes from now
    returns session and expiresAt

current (session: Session) : returns (subject: Subject)
  where session is unknown or expired
  then
    refuses UNKNOWN_SESSION "This session is not active."
  where session is active
  then
    returns its subject
```

## Queries

```queries
_active (session: Session) : optional (subject: Subject, expiresAt: DateTime)
  Sessions(session) -> (subject, expiresAt)
  expiresAt > now
```
````

The Rust generated from this specification has a row type for `Sessions`, a
typed `Session` identifier, input and output types for each action, and one
trait whose methods are the actions. The compiler rejects an implementation that
is missing an action, returns the wrong shape, or refuses with a code the
specification does not list:

```rust
pub struct Sessioning {
    pub lifetime: Duration,
}

impl sessioning::Actions for Sessioning {
    fn start(&self, tx: &mut Tx<sessioning::State>, i: StartIn) -> Result<StartOut, Refusal> {
        let expires_at = tx.now() + self.lifetime;
        let session = tx.sessions().add(SessionFields { subject: i.subject, expires_at });
        Ok(StartOut { session, expires_at })
    }

    fn current(&self, tx: &mut Tx<sessioning::State>, i: CurrentIn) -> Result<CurrentOut, Refusal> {
        match tx.sessions().get(i.session) {
            Some(s) if s.expires_at > tx.now() => Ok(CurrentOut { subject: s.subject }),
            _ => Err(refuse!(UNKNOWN_SESSION)),
        }
    }
}
```

`Tx<sessioning::State>` exposes only Sessioning's declarations, which is how the
type system enforces concept independence. The handle is also the only source
of fresh identities and of the current instant, so an action's behavior is a
function of its input and the transaction's state. The engine relies on that to
roll an action back and to re-execute a flow under optimistic concurrency.

The `where`/`then` branches of an action remain readable prose in version 1;
the engine checks their signatures and refusal codes but not their effects.
[Executable action branches](#executable-action-branches) proposes letting
simple actions run directly from the specification.

### State in Simple State Form

SSF already describes state as relations: identities are implicit, and fields
relate members to values or other identities. The current design guide says
"tables, documents, indexes, caches, and serialization formats are
implementation choices." That is exactly the freedom the engine needs, so SSF becomes the storage schema without changing what it means.
The engine chooses the physical layout:

| SSF | Storage the engine derives |
| --- | --- |
| `a set of Items with` scalar fields | One row per Item, with a column per scalar field and a generated identity. |
| `a seq of Items` | The same rows, plus a position; arrival order unless an action places a member. |
| `a Settings with` | A single row. |
| `a set of Users` where `User` is external | One row per User, keyed by the external identity. |
| `a watchers set of Person` (a collection field) | A separate relation of (member, value) pairs; `seq` adds a position. |
| `a set of Verified Users with a verifiedOn Date` | A membership relation keyed by the parent's identity, holding the subset's own fields. |
| `a set of Completed Items where status is DONE` | No storage for membership: a filter on the parent. Its own fields are stored keyed by the parent's identity. |
| `optional` | A column that may be absent. |
| `unique` field or line | A unique index. |
| `alias` | Nothing; another name for the same declaration. |

The engine builds every other index from the access patterns of the
application's reads; a specification never mentions indexes.

Because the engine sees every write, it can enforce at commit the structural
obligations that the SSF reference today calls "an obligation on the actions,
which tooling cannot check":

- uniqueness, for `unique` fields and lines;
- presence of every field not marked `optional`;
- membership: a field typed by a subset, such as `a sponsor Verified User`,
  holds a member of that subset;
- references: every individual the state refers to is a member of its plain
  set, and removing a member that is still referred to fails.

Each check is an index lookup per written row, so its cost follows the size of
the flow's writes, not of the data. A violation is a fault: the flow rolls back,
and the diagnostic names the declaration and the obligation. Today these
violations go unnoticed until something reads the inconsistent state.

`Rule:` lines stay prose, and the engine makes no claim about them.

### SSF extensions under consideration

Commons' 55 specifications have 837 State lines, including 270 `Rule:` lines
and only 6 `unique` constraints. A rough keyword classification of those rules
(the categories overlap) shows what authors needed and could not state formally:

| Kind of rule | Approx. lines | Example from commons | Proposal |
| --- | --- | --- | --- |
| At most one per key | 50 | "at most one attendance exists per gathering and attendee" | Already expressible as `unique gathering and attendee`; the checker should recognize the phrasing and suggest the line. |
| Comparisons between fields | 80 | "valid only when availableAt is on or before dueAt and an optional closeAt is on or after dueAt" | `Check:` lines: formal, enforced per written row, written in SSF's English, e.g. `Check: availableAt is on or before dueAt`. |
| Exclusive alternatives and presence | 54 | "at most one establishment or retirement, never both" | A way to declare that subsets are disjoint, and optionally that they partition their parent. |
| Never, once, permanently | 48 | "heardAt never moves backward" | Stays prose in State: these relate two states, so they belong in action branches. |
| Scope statements | 30 | "Attending does not decide who may attend" | Belongs in Purpose. |
| Expiry | 15 | "eligible for expiry a day after heardAt" | Behavior, not state: the `Timing` concept and an action. |

Other extensions that the engine needs or that issue #9 recorded:

- **Value records.** A Types declaration such as `PolicyRow is a record with`
  fields, usable as a field value or in a collection. Values have no identity
  and are stored, not indexed. Commons stores arrays inside documents in 15
  concepts.
- **Numeric precision.** `Integer` and `Decimal` alongside `Number`, and a
  `Duration` primitive. Grades need exact decimals; counters and positions
  should be integers.
- **Unguessable identities.** A way to say that a set's identities, such as
  sessions or invitation codes, must be secret, so the engine generates 128
  random bits instead of a sequential identifier.

The existing `packages/ssf` parser and its tests are the starting point: the
Rust parser should accept everything they accept, and their test cases become
its conformance suite.

### Transparent query bodies

A query in the Queries fence may have a body written in the composition
language, over the concept's own declarations. A declaration is read like a
query whose inputs are any of its fields or its identity, named for its
singular type: `Sessions(session) -> (subject, expiresAt)` reads the session's
fields, and `Comments(target) -> (comment, author, content)` reads every
comment on a target. A query with a body is transparent; a query without one is
implemented in Rust and is opaque.

### Executable action branches

The branch notation in Actions is already close to formal: a condition, effects
such as `add a new comment with target, author, and content` or `delete
comment`, and a terminal `returns` or `refuses`. If the effects were restricted
to adding, updating, and removing members of the concept's declarations, simple
actions could run directly from the specification with no Rust. Many of
commons' 241 actions appear to have this shape; counting them is part of that
work. Those concepts would then reload without
recompiling, which brings concept design into the live-editing loop, and their
write sets would be known before they run. Actions that hash, call out, or
compute in ways the notation cannot express stay in Rust. This is proposed for
after milestone 2, once the specification parser exists.

### Choosing between query kinds

A query should be transparent whenever its body is a relational pattern:
lookups by key or index, filters, joins among the concept's own relations,
ordering, and the aggregates the language supports. Transparent queries are
what the optimizer can inline, so they cost nothing extra when a composition
nests them. The slow paths measured in commons are made of reads of this kind,
issued once per row: its documented thread index request takes 1840 ms and 296
MongoDB commands. Commons also has 54 queries that return a whole list in one
row only to avoid per-row reads; under this design they can return rows.

An opaque query is the escape hatch for any read that a pattern cannot express.
It receives a batch of inputs and returns one result set per input, so the
engine can always call it once per plan step rather than once per row:

```rust
fn _search(&self, view: &View<searching::State>, inputs: &[SearchIn]) -> Vec<Vec<SearchOut>>;
```

A concept whose read is naturally per-row can implement the batch with a loop.
The engine treats an opaque query as a table function with required inputs: it
plans the steps around it but cannot look inside.

A **function** is a pure computation that belongs to a concept, such as
`Authenticating.hash(password)` or `Grading.letter(score)`. Compositions can
call it in `where` clauses. Because a function reads no state, the engine can
evaluate it outside the write path and cache its results.

The composition language itself provides a fixed set of built-in operators for
glue: arithmetic, comparison, boolean logic, string and list operations, and
time arithmetic.

Some pure computations combine data from several concepts and belong to none of
them. Commons' course grade calculation takes whole-class data from 11 concepts
and applies late rules, drop-lowest, weighting, rounding, and letter
thresholds; its live walls build model prompts and parse the replies. These go
in a **function library**: a Rust crate of pure functions that compositions can
call, with signatures declared in Markdown in the same way a concept declares
its own. Concepts cannot call function libraries, so a concept never
depends on code outside itself. A function that fits one concept should still
live on that concept.

Concepts and function libraries may read **configuration**, such as secrets or
the public origin, which is fixed when the application starts. A function that
reads configuration is still deterministic for the life of the process.

### State that is not rows

Some state is a poor fit for relations: a full-text index, a vector index, a
spatial index. A concept may declare a **derived index**, a Rust structure that
the engine updates after each commit from the inserted, updated, and deleted
rows of that concept's relations. Opaque queries can read it. The relations
remain the only source of truth, so rollback and recovery never need the
index's cooperation; after a restart, the engine rebuilds the index from the
relations.

A derived index is updated at commit, so it does not reflect the writes of the
flow that is still running. A flow that needs to read its own uncommitted writes
must read relations.

A concept may not keep any other mutable state. Mutable state outside the
relations would escape rollback, and a flow could then leave a half-applied
change behind, which is exactly what transactions are meant to rule out.

### The outside world as concepts

Effects on the outside world, such as sending email or calling a payment
service, are modelled as concepts with drivers. The concept's action records
the intent as a row in one of its relations, inside the flow's transaction. A
**driver**, a Rust task owned by that concept, observes committed rows of that
relation, performs the input or output, and reports the outcome by asking one
of the concept's actions, which starts a new flow:

```text
flow 1:  Board.Comment ... Emailing.send(to, body) -> (message)   [row: pending]
commit
driver:  deliver message
flow 2:  Emailing.delivered(message)        or  Emailing.failed(message, reason)
```

Because the intent commits with the flow, an email is never sent for a flow that
rolled back. Because the pending row is durable, a driver that crashes resumes
from it after restart. Delivery to the external service is therefore
at-least-once; a driver that needs exactly-once behavior must pass an
idempotency key, and the pending row's identifier serves that purpose.

Inputs from the outside world have the same shape in reverse. A webhook
endpoint or a timer is a driver that asks an action. Time is handled the same
way: a standard-library `Timing` concept stores scheduled rows, and its driver
asks `Timing.due(job)` at the stored time, so reactions can implement delays,
cooldowns, expiry sweeps, and periodic work. The engine has no separate timer
feature.

A driver reads and writes only its own concept. A decision that depends on other
concepts belongs in a reaction around the driver's actions. Commons' mail worker
currently reads the application's mail-eligibility rules before sending; here,
Mailing's driver would ask `Mailing.due(message)`, a reaction would check
eligibility and ask either `Mailing.dispatch(message)` or
`Mailing.cancel(message)`, and the driver would send only dispatched messages.
Commons' model-participant worker, which reads six concepts and then asks
actions on a timer, becomes `Timing` plus reactions in the same way.

## Compositions

Reactions, views, formers, endpoints, and concept instances are written in
`.sync` files. The language has one goal: a reader should see the data flow
without knowing a host language. It uses braces rather than indentation, a
small fixed set of keywords, and one form for every call, so that a
syntax highlighter, a tree-sitter grammar, and later a structured editor are
straightforward to build.

### Calls and bindings

Every call to an action, query, view, or function has the same shape. Inputs
are named; a variable whose name matches the parameter can stand alone.
Outputs are bound after `->` the same way:

```text
Commenting.add(target: post, author: user, content) -> (comment)
```

passes `post` as `target`, `user` as `author`, and `content` as `content`, and
binds the returned `comment`.

An output binding always introduces a new variable. Binding a name that is
already in scope is a compile error, so a pattern can never turn into an
accidental equality join. To constrain a value, pass it as an input or compare
it explicitly.

### Instances

Concept type parameters are bound once per application, which replaces the
`instances` block of today's `types.md`:

```text
use Authenticating
use Sessioning<Subject = Authenticating.Account>
use Posting<Author = Authenticating.Account>
use Commenting<Target = Posting.Post, Author = Authenticating.Account, Content = Text>
```

The checker uses these bindings to reject, for example, a `Posting.Post` passed
where an `Authenticating.Account` is expected.

One concept may be used more than once under different names, each with its
own relations: `use Trashing as Archiving`. Commons runs 64 instances of 55
concepts this way.

### Endpoints

An endpoint is a sequence of steps. Each step transforms the current set of
bindings: an action or query step extends each binding with its outputs (a step
that returns several rows multiplies the bindings, as `where` does today), and
`if` partitions them. `respond` ends a path.

```text
endpoint POST "/board/comment" (session, target, content) {
  Sessioning.current(session) -> (subject: user)
  if Posting._get(post: target) {
    Commenting.add(target, author: user, content) -> (comment)
    respond (comment)
  } else {
    respond error POST_NOT_FOUND
  }
}
```

`if` is exclusive: the first branch whose condition yields a row runs, and
`else` runs only when none did. This replaces the pair of `where(...)` and
`where(no(...))` siblings in today's `AddComment`.

Input types are inferred from use: `session` flows into
`Sessioning.current(session:)`, so it is a `Sessioning.Session`. The inferred
types drive request validation and the generated TypeScript client.

Steps that many endpoints share, such as resolving and refreshing a session,
are written once as a named `steps` block and included by each endpoint.
Commons currently performs that work in its HTTP edge by calling a concept
implementation directly, outside the engine; as included steps, it runs inside
the flow's transaction.

### Reactions

```text
reaction NotifyPostAuthor
  when Commenting.add(target: post, author: commenter) -> (comment)
  where Posting._get(post) -> (author: owner)
        commenter != owner
  then Notifying.notify(recipient: owner, about: comment)
```

The trigger postures of the current engine are kept: an action may be watched
when it is asked, when it returns, or when it refuses (`when ... refused CODE`).
A reaction may also be marked `deferred`, which runs it after the flow's other
work has drained and before the flow commits; this replaces
`.afterFlowSettles()`.

### Views and formers

```text
view OpenDiscussionOf(circle) -> optional (discussion) {
  Selecting._current(scope: circle) -> (selection)
  Discussing._openFor(subject: selection) -> (discussion)
}

former Board() {
  posts: each Posting._all() -> (post, author, content) {
    post, author, content,
    comments: each Commenting._for(target: post)
  }
}
```

`each Q(...)` without a body produces the query's rows as records. A former's
shape is its output type, so the generated client knows the exact response
type of every endpoint that returns it.

### Reads that commons requires

Commons uses `compute` 374 times, mostly to join, filter, count, and order lists
that a query returned whole. To express those reads as transparent plans
instead, the language needs:

- **Aggregates:** `count`, `sum`, `min`, `max`, and `distinct` over a step's rows,
  grouped by the bindings in scope.
- **Collection:** `collect` gathers rows into a list value, so a function such as
  the course grade calculation can receive whole-class data.
- **Ordering:** `order by`, `first`, and `limit` in queries, views, and formers,
  which also gives feeds paging.
- **Alternatives:** `either { ... } or { ... }` for views with several branches,
  such as commons' audience and standing-grade rules.
- **List and record values**, with list operators (membership, length,
  deduplication) and string templates.

Anything beyond these, such as commons' sampling recursion over relay legs or
its relay edit-script diff, is a function.

## Execution

### A flow is a transaction

An outside input starts a flow and opens a transaction. Every action in the
flow, and every reaction that fires, runs inside that transaction. The flow
commits when no reaction remains to run, including deferred ones, and the
endpoint's response is released only after the commit is durable.

Within the flow, the current engine's ordering rules are kept, because they are
observable and the TypeScript engine is the reference for differential tests:

- For one landed occurrence, every matching reaction's `where` is evaluated
  before any of their consequences runs, so one sibling consequence cannot
  change another sibling's guard.
- Consequences run depth-first: a consequence's own cascade finishes before the
  next sibling starts.
- The flow has one instant, read once when the flow starts. `now` and
  `tx.now()` both return it.

What changes is failure. Each action runs inside a savepoint. A **refusal**
rolls back that action's own writes, so a refused action has no effect, and the
refusal is an occurrence that reactions can match, as today. Concepts that
write and then refuse must change: today's message-board `Sessioning.current`
deletes an expired session and then refuses, and under this design the
deletion is discarded, so expiry cleanup moves into `start` or a scheduled
sweep. A **fault**, which
is a panic in concept code or a violated engine invariant, rolls back the whole
flow; an endpoint then answers `INTERNAL_ERROR`. There is no longer a state in
which a flow has applied some of its actions and failed between others.

Refusals on an endpoint's own steps follow one rule:

- **Unhandled:** when a step refuses and the endpoint has no `refused` branch
  for it, the whole flow rolls back and the endpoint answers with the refusal.
  The request failed as a whole. Commons has an open issue that this rule
  removes: creating a discussion creates a post, starts its conversation, and
  then sets its audience, and a failure before the last step leaves a committed
  discussion that nobody can open.
- **Handled:** when the endpoint has a `refused` branch for the code, the flow
  continues and commits. Writing the branch states the intent, such as
  recording a failed sign-in before answering with the error.

A refusal inside a reaction stops only that reaction's path, as today; the other
paths continue, and the refused action has no effect. Rolling back a person's post
because a notification reaction refused would be wrong. Where a reaction must
cancel its whole flow, it says so with `abort CODE`.

Differential tests against the TypeScript engine will show different state
when an endpoint wrote before an unhandled refusal; that difference is
intended.

### Parallel execution, serial commit

Reads never wait for writes. An endpoint whose steps contain no action, which
the checker determines from the `.sync` source, runs on a snapshot of committed
state on any core. Most traffic is reads: commons' live screens and phones poll
every one to three seconds.

Flows that write are executed with optimistic concurrency. Each flow runs on
its own thread against a snapshot, and `Tx` records the rows and index ranges it
read and the rows it wrote. A single commit thread then validates each flow in
turn: if nothing the flow read has changed since its snapshot, the commit
thread applies its writes; otherwise the flow is discarded and re-executed on a
fresh snapshot. A re-executed flow behaves correctly because concept code
reads time, fresh identifiers, and state only through `Tx`, and effects on the
outside world happen only after commit.

A simpler design would execute all writing flows on one thread, as VoltDB's
partitions and Redis do. That design is fast while every flow is short, but
commons runs scrypt inside four Authenticating actions, and a class signing in
at once would serialize every hash behind one thread. Under optimistic
concurrency the hashes run in parallel, and only validation and application,
which are short, are serial. Version 1 of the core (milestone 1) still runs
flows on one thread; the commit protocol arrives with the server (milestone 4),
without changes to concept code.

Optimistic concurrency performs badly when many flows write the same row. The
commons concepts that keep counters only to break ties in creation order would
make every insert conflict. Here, arrival order is provided by the engine: each
inserted row carries its commit sequence, which queries can `order by`, so
those counters are not needed.

### Durability

A commit appends one record to a write-ahead log: the rows the flow inserted,
updated, and deleted. The commit thread batches commits, so one disk sync covers many
flows (group commit). Periodic snapshots of the relations bound the log's
length and the recovery time; a snapshot is written from a read snapshot in the
background, without stopping commits. Recovery loads the latest snapshot and
replays the log after it.

The log records row changes rather than inputs. Replaying inputs would
re-execute concept code, which breaks as soon as a concept is recompiled with
different behavior.

The whole data set is held in memory. This is the fastest option and suits the
applications sync-engine is used for today; commons' performance notes test
with about 9,400 forum posts in 800 discussions. A data set larger than memory
would need a disk-backed implementation of the store, which the store's
interface leaves room for.

### Migrations

A concept's crate carries migrations for its own relations, written in Rust
over the old and new row types. Some changes move data between concepts, as
three of commons' 14 migrations do, so an application may also declare
migrations with access to every concept's relations. All pending migrations
run at startup, before the server accepts requests, in one transaction; a ledger
in the store records which have run. A migration can report that it is blocked,
for example by duplicate rows that a new key forbids, which stops startup
without changing data.

### Planning reads

Every read the application can perform is known when it loads: each reaction's
`where`, each view, each former, and each endpoint step. The engine plans them
all at load time:

1. Inline transparent queries and views into the read that uses them.
2. Choose a join order, preferring steps whose inputs are already bound and
   whose declared cardinality is smallest (`key`, `optional`, `many`).
3. Record each relation access pattern, and build exactly the indexes those
   patterns need. Applications do not configure indexes.
4. Turn each nested `each` in a former into one query per nesting level,
   parameterized by the set of parent keys, instead of one query per parent row.
   The results are grouped by parent and assembled into the response. The
   message board's `Board` costs two relation scans regardless of the number of
   posts.
5. Batch every opaque query step across the bindings that reach it.

Plans are compiled once into closures and executed without re-planning per
request.

### Values and identifiers

Values are booleans, integers, decimals, floats, text, instants, durations,
entity identifiers, lists, and records. Columns that the planner joins or
indexes hold scalar values; lists and records can be stored and passed but are
not indexed.

Internally, entity identifiers are 64-bit integers and strings are interned;
text encodings exist only at the HTTP boundary. Identifiers that leave the
server are encoded with a server key so that they do not reveal creation order
or counts. A set whose identities must be unguessable, such as sessions, uses
128 random bits instead (see the SSF extensions above).

## Repository layout

Concept specifications stay as they are written today, and become executable.
Everything else in the current `design/` folder moves to a single home:

| Today | Here |
| --- | --- |
| Concept specification (Markdown, SSF) | Unchanged in form; the engine reads State, signatures, refusals, and query bodies |
| Purpose and Principle | Unchanged; a Principle may also be checked by a scenario test |
| `types.md` concrete types and instances | `use` declarations in a `.sync` file |
| Composition prose | Comments in `.sync` files |
| `endpoints` blocks | `endpoint` declarations |
| Generated Markdown read-backs | Not needed; the `.sync` source is the readable form |
| Generated `wire.ts` | Still generated, from endpoint types, for frontend clients |

An application is a Cargo crate of concepts, each a specification beside its
Rust implementation, and a directory of `.sync` files.

## Testing and measurement

- **Principles as tests.** A concept's crate can turn its Principle into a
  scenario test, so the principle is checked as well as described.
- **Differential tests.** The message board is ported first, and the same request
  traces run against the TypeScript and Rust engines; responses must match
  except where this document changes semantics on purpose.
- **Benchmarks from the first milestone.** Throughput and latency for the message
  board and for a commons-shaped workload, against the TypeScript engine and a
  hand-written Rust baseline over the same store. The baseline answers how
  much the engine's generality costs.
- **Commons baselines.** Commons documents three slow paths with measurements,
  which become the acceptance benchmarks for milestone 5: the thread index
  (1840 ms and 296 MongoDB commands for one request), the live `arrive` poll
  (567 ms median and 1112 ms at the 95th percentile with 150 phones polling),
  and the gradebook, which reads per student and then per grade.

## Milestones

1. **Core.** Values, relations, transactions with savepoints, the concept trait,
   query IR with a straightforward executor, flows and reactions. Message board
   concepts written by hand against the trait. No parser yet.
2. **Language.** Parsers and checkers for specifications (SSF, signatures,
   query bodies) and `.sync`, lowering to the IR, Rust code generation from
   specifications, and tree-sitter grammars for the `.sync` language and for
   the specification fences inside Markdown. The message
   board written entirely in the new form, with differential tests.
3. **Optimizer.** Inlining, join ordering, index selection, nested-former
   splitting, opaque batching. Benchmarks against the TypeScript engine.
4. **Server.** HTTP endpoints, snapshot reads, optimistic concurrency with a
   serial commit thread, the write-ahead log, snapshots, recovery, migrations,
   drivers, and the `Timing` concept.
5. **Commons.** Port the thread index, the live `arrive` poll, and the gradebook,
   and benchmark them against the measurements above; then the rest of the
   application.
6. **Live editing.** Reload `.sync` files, and specifications whose actions
   are executable, on save, and replay a recorded scenario against the new
   rules.

## Decisions

1. **Unhandled refusals roll back.** See [A flow is a transaction](#a-flow-is-a-transaction).
2. **No shadowing.** An output binding never reuses a name in scope, including
   inside nested `each` bodies. A body-less `each Q(...)` covers the common
   case of passing rows through. Revisit after porting part of commons.
3. **Functions shared with the frontend.** Results students and other readers
   see are computed on the server. Where a screen needs instant local
   recomputation, as commons' gradebook does when staff compare a draft grading
   policy with the saved one, the same function library is built to
   WebAssembly with generated TypeScript types. There is never a second,
   hand-maintained TypeScript implementation.
4. **No recursive views in version 1.** Commons' relay sampling, the only
   recursion it needs, stays a function over collected rows. Recursive views can
   be added later without changing existing syntax, when a second use appears.
5. **Polling in version 1.** Push subscriptions wait until benchmarks show
   polling is too slow. When they are added, reads that use `now` must be
   re-evaluated as time passes, not only when rows change.

## Open questions

1. **SSF extensions.** Which of the extensions in [SSF extensions under
   consideration](#ssf-extensions-under-consideration) to adopt, and their
   syntax: `Check:` lines, disjoint subsets, value records, numeric
   primitives, and unguessable identities.
2. **Executable action branches.** Whether to make simple action branches
   executable after milestone 2, and which effects the notation allows.
