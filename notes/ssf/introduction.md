# SSF Proposal

Hand-written document, though with not too much sleep :-)

In this document I discuss the syntax and semantics for the proposed SSF (the
document is self-contained and doesn't assume the old syntax). The examples in
sections 1–6 are snippets of complete concept files that the engine compiles;
the full concepts are in [examples.md](examples.md). Beyond SSF itself, I cover
what SSF doesn't promise and some tempting modeling mistakes, with examples from
commons; how SSF reads as relations and compares with SQL and MongoDB; and what
the engine generates from a spec.

The idea behind all of it: keep the language minimal, with a few simple
primitives, while making it pleasant to use. I'd rather extend a form the
language already has than add a keyword, and avoid arbitrary limits. The
language also never changes your words: keywords are fixed, and your names are
never inflected (that's why there's no pluralizer).

## 1. Sets and fields

```text
concept Authenticating

state
  a set of Users with
    a unique Username
    a PasswordVerifier
```

`a set of Users` declares a collection of members, each with an identity. The
engine picks each identity, and that identity carries no information about the
user. Each line under `with` is a field, required unless it says `optional`. A
field is named after its type with a lowercase first letter (`username`), unless
you name it yourself (`a reporter User`). `unique` means no two users can share
a username (more on that in section 5).

A set is named by its member type plus `s` (`Users` holds `User`); for any
other plural you write the singular yourself (`a set of Categories
(Category)`). Two fields of the same type need names of their own (`a sponsor
User`, `a candidate User`).

SSF has no primitive types of its own: any capitalized name in the state that
isn't a set, a subset, a parameter, a classification, or a singleton is a value
type, and it exists because it's used. `Username` and `PasswordVerifier` are
both value types. The concept's implementation decides what they are (text, an
scrypt hash, even a small struct) and when two are equal; what each one must
support follows from how the actions and queries use it. A misspelled type
isn't defined anywhere, so the build reports it.

One name is one type within a concept, which is why the examples write `a
dueAt Time` rather than `a DueAt`: two differently named types are unrelated
and can't be compared. That holds for every name, even `Time` or `Count`: a
concept's implementation defines its `Time` too, and the engine only hands an
action the current time to turn into one.

## 2. Parameters, identities, and singletons

```text
concept Sessioning [User]

state
  a set of Sessions with
    a User
    a unique TokenHash
    an expiresAt Time

  a Limits with
    a sessionLifetime Duration
```

`User` is a parameter: an identity belonging to another concept. Sessioning can
store it and compare it, but can't look inside it. Identities are immutable and
never reused, so a stale reference can never point to a new member.

A session has an identity and a token. The identity, chosen by the engine
(`Sessioning.Sessions~5` on the wire), is how other concepts refer to the
session. It's permanent and not secret: identities are numbered in order, so
anyone could guess one. That's why Sessioning needs a separate secret token,
which can also be replaced without changing the session's identity. It keeps
only the token's hash, so someone who reads the state still can't sign in;
`start` hands out the token itself once.

Only an owned top-level set or seq creates identities. A subset's members keep
the identities they already have, a parameter's come from another concept, and
a singleton, or an entry inside a member's row (section 6), has none. Callers
never choose an identity, and identities are distinct across sets, so a `User`
can never be mistaken for a `Post`.

`a Limits with ...` declares a singleton, giving the concept one `Limits`
record. The app sets it when it starts, before the first request – if it's
still missing, the app doesn't start. A singleton can also be truly optional
(`an optional Limits`) for a concept that can run without it (here, if sessions
could run without a configured lifetime). Use `optional` only if the concept
really runs without it for a while after startup; a placeholder starting value
would be a fake default. A singleton whose fields are all optional or
collections just starts empty.

## 3. Classifications

```text
concept Tasking [Assignee]

state
  a seq of Tasks with
    a Title
    an optional Assignee
    a dueAt Time
    a Stage that is Open, Done, or Canceled

  a set of Done Tasks with
    a doneAt Time
```

`a Stage that is Open, Done, or Canceled` is a classification that partitions
`Tasks` so every task is in exactly one stage. Each value names a subset
(`Open Tasks`, `Done Tasks`, `Canceled Tasks`). A classification can only be
declared directly in a top-level set or seq, so there are no stages inside
stages.

The same line declares both a field and a type. Each task has a `stage` field of
type `Stage`, named after its type like any field, and `Stage` can appear in
signatures (`getTasks() : many (Task, stage: Stage)`). You can name the field
yourself: `a workflow Stage that is Open or Closed` gives a field `workflow` of
type `Stage`. Outside Tasking, a task is only an identity, so other concepts get
its stage by calling a Tasking query that returns it, like `getTasks`.

`a set of Done Tasks with` adds fields that only done tasks have: `doneAt` is
required while a task is Done and removed when it leaves Done (i.e., deleted
from state). That's on purpose: a stage's fields are part of being in that
stage, and leaving the stage is what the action wrote, so no action has to
clean them up. A value that must survive leaving a stage belongs on the member
itself (for example `an optional lastDoneAt Time` on Tasks).

A classification can also be optional: `an optional Outcome that is Upheld or
Dismissed` puts a member in at most one stage, and in none until it has an
outcome. Use it when "nothing yet" really is nothing; name a waiting stage
instead when it has fields of its own or something refers to it.

In signatures, a classification type can be an input: `move(Task, to: Stage)`
accepts every value, and an action that rules some out says so with a
refusal. A subset can't be a type there (`finish(task: Open Task)` is an
error): membership changes over time while a type doesn't, so a subset type
would hide a precondition. Take a `Task` and refuse instead.

`finish(Task)` records the current time as `doneAt`. Actions read the current
time from the engine: it's the time of the request, the same for every action
in it, and never earlier than any time already committed. So everything one
request does shares one timestamp. An action takes a `Time` as input only when
someone chooses it, like a task's `dueAt` (or to carry an earlier moment into a
later request).

`seq` makes order part of the state, controlled by actions (such as appending
or moving one task before another). A `set` is unordered; the engine doesn't
track any hidden order for it. A subset can be a seq too (`a seq of Pinned
Tasks`), with an order of its own.

## 4. Plain subsets

```text
concept Noting [Author, Subject]

state
  a set of Notes with
    an Author
    a Subject
    a Body
    a Status that is Open, Resolved, or Archived

  a set of Disclosed Notes

  an optional Pinned Note
```

`Disclosed Notes` is a plain subset: a membership mark independent of `Status`.
A subset's name is one qualifier plus its set; stacking qualifiers
(`Archived Disclosed Notes`) is an error, since English reads that as "both"
while SSF would read it as a new set.
A note can be Resolved and Disclosed, or Open and not Disclosed. As a rule of
thumb, use a classification when every member is in exactly one of several
states, and a plain subset for a mark that may or may not apply.

`an optional Pinned Note` is a singleton subset: at most one note is the pinned
one. It names a member; it doesn't limit how many notes there are. Without
`optional`, exactly one note would have to be pinned from the moment the app
starts (a `when started` reaction sets it, or the app doesn't start). A pinned
note goes away when its note is deleted; if you'd rather the deletion fail until
someone deals with it, hold a reference instead (`an optional Highlight with a
Note`).

## 5. Uniqueness

```text
concept Flagging [User, Target]

state
  a seq of Flags with
    a reporter User
    a Target
    a Reason
    a Stage that is Open, Upheld, or Dismissed

  a set of Open Flags with
    unique reporter and target

actions
  flag(reporter: User, Target, Reason) : (Flag)
    refuses FlagAlreadyExists when the reporter already has an open flag on the target
```

A `unique` line does two jobs. First, the build generates an index-backed
lookup that returns at most one flag. Second, at every commit, the line acts as
a safety net: the engine checks the rows the request changed, and if an action
broke uniqueness, the whole request rolls back and the client gets an internal
error with a trace id. The engine never de-duplicates anything itself: the
`flag` action keeps the rule, using the lookup and refusing with
`FlagAlreadyExists`.

On a set, `unique` is a key: at most one user per username. On a stage or a
subset, it's a policy about members while they're in it, such as at most one
open flag per reporter and target. Once a moderator dismisses a flag, the
reporter can flag the same target again, and the dismissed flags stay.

To decide whether two keys are equal, the engine uses the value type's own
equality. If `Username` ignores case, `Ada` and `ada` are the same key.

A key counts only when every field in it is present, so two flags without a
reporter never collide (the checker warns about optional fields in a key; if
"none" should count as a value, make it a stage). Inside a set field's block,
`unique` means unique within one owner. And since only the committed state is
checked, swapping two values within one request is fine.

## 6. Relationships

Data about a member of another concept, or about a pair of members, takes one
of three shapes. Each has a different cost in the engine.

**One row per outside member**

```text
concept Tagging [Target]

state
  a seq of Tags with
    a unique Name

  a set of Targets with
    an applied seq of Tag
```

`Target` is a parameter, so `Targets` holds outside identities. Every target
that Tagging's state mentions has a row there (the engine checks this at every
commit, see section 7), with its applied tags in order, possibly none. Each row
is keyed by the target's identity, so no new identity is created and finding a
target's row needs no index. Writing `a seq of TagLists with a unique Target`
instead would give each list an unused identity and require an index to find
it.

Tagging knows nothing about a target itself; `Targets` is Tagging's own record
about each one. Since every target the state mentions is in `Targets`, a
required field there applies to all of them, so data only some targets have
goes in an `optional` field, or on a subset Tagging defines (e.g., `a set of
Locked Targets with a lockedAt Time`).

**Many rows per outside member**

```text
concept Bookmarking [User, Item]

state
  a set of Bookmarks with
    a User
    an Item
    a savedAt Time
    unique user and item
```

A user can bookmark any number of items, so each bookmark is a row of its own
in `Bookmarks`, with its own identity, keyed by the user and the item. A
relationship also gets its own set when something refers to it, when it has
stages or an order of its own, or when the same pair can occur twice (like a
flag filed again after a dismissal).

**Multiple entries inside a member's row**

```text
concept Grading [Learner, Item, Criterion]

state
  a set of Grades with
    a Learner
    an Item
    a Stage that is Draft, Released, or Excused
    a set of Criteria (Criterion) with
      a Score
    unique learner and item

  a set of Released Grades with
    a releasedAt Time
```

`a set of Criteria (Criterion) with a Score` gives each grade a score for each
criterion. The score belongs to the grade and criterion pair, so the same
criterion can score 8 on one grade and 6 on another. Removing a grade removes
its scores along with it. `Score` is a value type like any other (section 1).

`(Criterion)` names the member type explicitly. The default rule just strips a
trailing `s` from the set's name (`Grades` holds `Grade`), which doesn't work
for `Criteria`. If the name has no final `s` to strip, the checker reports an
error and asks you to name the member type.

The engine records every change to the state in a journal, and it writes each
changed row in full. Since a grade's scores live inside the grade's row,
changing a single score writes the whole grade again, scores and all. That's
cheap for a handful of criteria, but the cost adds up as a collection grows,
which is why bookmarks get a set of their own.

Across all three shapes, the declaring side decides ownership: whatever a
member's declaration contains goes away with it. A reference held anywhere else
must still point to a member, so deleting a member that something still refers
to fails at commit until the reference is dealt with. A collection field is
never `optional` either: empty means unset, and it's `[]` on the wire.

## 7. Commit checks

At every commit, the engine checks what the request changed:

1. every member the state refers to is in its set
2. required fields are present, including a stage's fields and a singleton
3. a field typed by a subset holds a member of that subset
4. uniqueness holds

If any check fails, the whole request rolls back with an error naming the
declaration. The engine doesn't repair anything; the request just fails.
Automatic cleanup would be behavior nobody wrote down, so an action removes
what depends on a member, or refuses. The checks are always on, in production
too, and they cost what the request writes, not how much data exists.
`Rule:` lines are prose for human readers and aren't checked by the engine.
Derived values (an average, a count) belong in queries rather than state.

## 8. What SSF doesn't promise

The four commit checks are all the engine promises about state. Several common
rules stay with the actions, with a `Rule:` line for readers:

- **A reference that must share an owner.** In `a set of ReadPositions with a
  User, a Room, a lastRead Message`, nothing stops the message from belonging
  to a different room.
- **Ranges that must not overlap.** Two reservations for the same room, from
  10:00 to 12:00 and from 11:00 to 13:00, satisfy every declaration.
- **Counts and quorums.** "Approved after two of three approvers sign" is up to
  an action deciding when to move a request to Approved. Since a stage's fields
  go away when a member leaves that stage, signatures that must outlive Pending
  belong outside it.
- **The shape of a graph.** Nothing stops a version from being its own
  ancestor, or a reply's parent from being in another conversation. Actions
  keep a tree a tree, for example by only ever attaching to existing nodes.
- **Sums that must balance.** Every posting in a ledger transfer can be valid
  even if the transfer as a whole doesn't sum to zero.
- **A list without repeats.** In a ranked ballot, `a choices seq of Candidate`
  can list the same candidate twice.
- **One subset inside another.** If every trusted user must also be verified,
  the actions have to keep that rule; revoking verification without removing
  trust still commits.
- **Identities for computed things.** The occurrences of a recurring event have
  no identity until a concept stores them.
- **Transitions.** "A canceled task never reopens" is about how state changes,
  not what it is, so it stays with the actions.

Two small extensions would cover the most common of these: a reference that
must share an owner with another field, and uniqueness across several stages of
one classification (at most one Held or Confirmed reservation per room and
slot). I'm leaving both out to keep SSF minimal yet useful, and would add one
only if real concepts keep needing it.

## 9. Tempting mistakes

Most of these come from concepts in commons, written before the current rules
existed.

**Separate subsets for states that exclude each other.** In commons, Flagging
declares

```text
a set of Open Reports
a set of Upheld Reports
a set of Dismissed Reports
```

Written this way, nothing stops a report from being Upheld and Dismissed at the
same time. Publishing states the same kind of rule in prose ("Rule: every
edition is in exactly one of open or closed"). A classification builds "exactly
one" into the structure: `a Stage that is Open, Upheld, or Dismissed`.

**A state hidden in a value.** Commissioning uses `a status String` with "Rule:
status is exactly one of prepared, declined, accepted, completed, failed". It
also writes "an empty preparation account prepares work; a nonempty account
declines it". A classification with stage fields expresses both the states and
the data each one holds:

```text
a Stage that is Prepared, Declined, Accepted, Completed, or Failed

a set of Accepted Commissions with
  an acceptedAt Time
```

**An optional field that stands for a stage.** In Publishing, `an optional
closedAt Date` means "closed", and in Commissioning, `an optional acceptedAt
Date` means "accepted". Written as a stage field (`a set of Closed Editions with
a closedAt Time`), the field is required in that stage and absent outside it,
and the engine checks that at every commit.

**A new identity for data about an outside member.** In commons, Profiling
declares

```text
a set of Profiles with
  a user User
  a displayName String
  a bio String

Rule: each user has at most one profile.
```

That gives each profile an identity nothing needs and leaves "at most one" in
prose. Putting the fields on the parameter's set expresses the same thing in the
structure: `a set of Users with a DisplayName, a Bio`. Tagging's `Tagged`
entries, one per target, are the same case.

**Order that's only implied.** About 30 commons sets are listed in arrival
order without saying so. A set has no order to rely on, so under SSF they'd be
a `seq`.

**Exactly one of two fields.** `an optional User` and `an optional Group` with
"Rule: exactly one" is a classification in disguise: `a Kind that is Personal or
Shared`, with `a set of Personal Grants with a User` and `a set of Shared Grants
with a Group`.

**A subset-typed field used as a precondition.** `a Review with a Done Task`
promises the task stays Done for as long as the review exists, so reopening the
task breaks the commit. If you meant "only review done tasks", write `a Task`
and let the action refuse.

**A stored value that can be computed.** Conversing stores `a depth Number`
next to `an optional parent Node`, with a rule that a reply is one level deeper
than its parent. Every action that adds or moves a node then has to keep the
depth in sync. A query can compute it instead.

**Primitives.** Fields like `a reason String`, `a createdAt Date`, and `a
successful Flag` say how a value is stored rather than what it means. A value
type (`Reason`, `Time`) lets the implementation choose the representation and
equality. A yes-or-no fact is usually a plain subset (`a set of Successful
Receipts`).

**An identity used as a credential.** In commons, Sessioning has no token, so
the browser sends the session's own identity. Since identities are permanent
and numbered in order on the wire, a client can guess them. Making the
credential a value (a token, kept as `a unique TokenHash`) lets you replace it
without changing the identity other concepts hold.

## 10. SSF as relations

A concept's state is a set of finite relations; each declaration introduces a
relation and a constraint:

| SSF | Relation | Constraint |
| --- | --- | --- |
| `a set of Tasks` | `Tasks`, a set of identities | identities are never reused |
| `a Title` | `title ⊆ Tasks × Title` | a total function on Tasks |
| `an optional Assignee` | `assignee ⊆ Tasks × Assignee` | a partial function |
| `a seq of Tasks` | `position: Tasks → 0..n−1` | a bijection: one place per task |
| `a Stage that is Open, Done, or Canceled` | `stage: Tasks → {Open, Done, Canceled}`; `Open, Done, Canceled ⊆ Tasks` | each subset is the tasks with that value, so the subsets partition Tasks |
| `a set of Done Tasks with a doneAt Time` | `doneAt ⊆ Done × Time` | total on Done, empty elsewhere |
| `a set of Disclosed Notes` | `Disclosed ⊆ Notes` | none |
| `an optional Pinned Note` | `Pinned ⊆ Notes` | at most one member |
| `a set of Targets with an applied seq of Tag` (where Target is a parameter) | `Targets ⊆ Target`, `applied: Targets → seq of Tag` | keyed by another concept's identities; none new |
| `a set of Criteria (Criterion) with a Score` | `criteria ⊆ Grades × Criterion`; `score: criteria → Score` | score is total on the pairs in `criteria` (an optional field would be partial) |
| `unique reporter and target` in Open Flags | | `(reporter, target)` is injective on the Open flags where both are present |
| `a Limits with ...` | `Limits` | exactly one member |

`0..n−1` is the logical reading of a seq; the engine stores order as spaced
tags, so moving a member writes only that member.

In first-order terms, the Flagging rule is

```text
all f, g in Open | f.reporter = g.reporter and f.target = g.target implies f = g
```

which is how you'd write it in Alloy. A state declaration is close to an Alloy
signature with facts, except that Alloy reasons about every possible state while
the engine checks the single state it has at each commit.

### SQL

Tasking and Flagging as tables:

```sql
CREATE TABLE tasks (
  id       BIGINT PRIMARY KEY,          -- the identity
  position BIGINT NOT NULL UNIQUE,      -- seq: the order is data
  title    TEXT NOT NULL,               -- a value type, here text
  assignee BIGINT,                      -- optional; another concept's id, no foreign key
  due_at   TIMESTAMP NOT NULL,
  stage    TEXT NOT NULL CHECK (stage IN ('Open', 'Done', 'Canceled')),
  done_at  TIMESTAMP,
  CHECK ((stage = 'Done') = (done_at IS NOT NULL))
);

CREATE UNIQUE INDEX one_open_flag ON flags (reporter, target) WHERE stage = 'Open';
```

A plain subset maps to a boolean column or a separate table of ids. A
parameter's set is a table whose primary key is the other concept's id. Fields
on a set field become a table with primary key `(grade, criterion)` that
cascades on delete when the grade is removed. A singleton is a one-row table; a
value type is closest to a SQL `DOMAIN`.

### MongoDB

A set maps to a collection, with a plain subset stored as a boolean flag; a
parameter's set is a collection whose `_id` is the other concept's id. A
classification becomes an enum field, and a stage's own fields appear only on
documents in that stage. Fields on a set field become an embedded array of
`{criterion, score}`; uniqueness inside a stage uses a unique index with a
`partialFilterExpression`. A document validator can require `doneAt` exactly
when the stage is Done, but nothing checks that ids refer to existing members,
so application code has to.

### Not a bijection

The mapping only goes one way:

- Every SSF state declaration has exactly one relational reading, and
  declarations that mean different things get different schemas.
- Most SQL or MongoDB schemas have no SSF form. SSF can't express foreign keys
  between concepts, cascades across them, composite natural keys used as
  identity, arbitrary `CHECK` constraints and triggers, or a column that's null
  for no stated reason. SSF leaves these out on purpose: a concept refers to
  another concept's members only by opaque identity, and nothing in its state
  can constrain another concept.
- Some SSF constructs require several SQL features, or no SQL feature can
  express them. A seq needs a position column that code keeps dense. Enforcing
  that stage fields exist in their stage and nowhere else takes a `CHECK` per
  stage, while a field typed by a subset (`a Done Task`) needs a trigger, or a
  foreign key to a separate table of done tasks. Since non-reuse of identities
  is a property of history rather than a single state, no table constraint can
  capture it.

SSF is a logical model, closer to an entity-relationship model with sum types
than to a storage format. SQL and MongoDB are two ways you could store it,
though the engine uses neither: it keeps the relations in memory, checks the
constraints at commit, and writes each commit's changes to a journal.

## 11. Generated Rust

At build time, each `.concept` file generates a Rust module. Here are
simplified excerpts for Tasking:

```rust
pub struct TaskId(..);              // an opaque identity, "Tasking.Tasks~7" on the wire

pub struct Task {                   // one row
    title: values::Title,
    assignee: Option<Assignee>,
    due_at: values::Time,
    stage: TaskStage,
}

pub enum TaskStage {                // the classification, with its stage's fields
    Open,
    Done { done_at: values::Time },
    Canceled,
}

impl TasksTx<'_> {                  // write access to the table
    pub fn append(&mut self, row: Task) -> TaskId;
    pub fn move_before(&mut self, id: TaskId, before: TaskId) -> bool;
    pub fn set_stage(&mut self, id: TaskId, value: TaskStage);
    pub fn done(&self) -> impl Iterator<Item = TaskId>;          // the Done Tasks subset
    pub fn by_assignee(&self, value: Assignee) -> impl Iterator<Item = TaskId>;
    // get, contains, iter, remove, a setter per field, ...
}

pub enum FinishRefusal { NotOpen }  // one enum per action, from its "refuses" lines

pub trait Actions {
    fn add(&self, tx: &mut Tx<'_>, title: values::Title, due_at: values::Time) -> TaskId;
    fn finish(&self, tx: &mut Tx<'_>, task: TaskId) -> Result<(), FinishRefusal>;
    // assign, cancel
}
```

For the other examples, the generated code follows what their state declares.
Flagging gets `find_open_by_reporter_and_target`, an index lookup that returns
at most one flag because the key is unique. Noting gets `disclosed_notes()`
with `add`, `remove`, and `contains`, and `pinned_note()` for the singleton
subset. Grading's `criteria` field becomes a map from Criterion to
`{ score }`. Sessioning's Limits is a required input when the state is
initialized at startup.

You write two things: a `values` module for the value types, and
implementations of `Actions` and `Queries` for the action and query bodies.
Since a done task's `doneAt` lives inside the `Done { done_at }` enum variant,
finishing a task is a single `set_stage(task, TaskStage::Done { done_at: now })`
call, where `now` is the current time from `tx.now()`. Queries receive
read-only access, so a query that tries to write won't compile. An action can
refuse only with the codes its spec lists, and actions and queries reach only
their own concept's state: anything about another concept comes in through
their inputs.
