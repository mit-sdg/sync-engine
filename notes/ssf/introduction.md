# SSF proposal

Following up on the group meeting, here is my SSF proposal. Three things changed
since the meeting: classifications are now written `a Stage that is Open, Done,
or Canceled`, and SSF no longer has containment sentences or stages inside
stages.

Every example below is a complete concept the checker accepts, trimmed to the
parts that matter. Sections 8 and 9 say what SSF doesn't promise and which
modeling mistakes are tempting. The last two sections cover SSF as relations
(with SQL and MongoDB equivalents) and the Rust code the build generates.

## 1. Sets and fields

```text
concept Authenticating

state
  a set of Users with
    a unique Username
    a PasswordVerifier
    an Email
```

`a set of Users` declares a collection of members, each with an identity. The
engine picks each identity, and an identity carries no information about the
user. Each line under `with` is a field, required unless it says `optional`. A
field is named after its type with a lowercase first letter (`username`),
unless you name it yourself (`a reporter User`). `unique` means no two users can share a
username.

SSF has no built-in primitive types: `Username`, `PasswordVerifier`, and
`Email` are all value types. The concept's implementation decides what they are
(text, an scrypt hash) and when two are equal (a username could ignore case). A
misspelled type isn't defined anywhere, so the build reports it.

## 2. Parameters, identities, and singletons

```text
concept Sessioning [User]

state
  a set of Sessions with
    a User
    a unique Token
    an expiresAt Time

  a Limits with
    a sessionLifetime Duration
```

`User` is a parameter: an identity belonging to another concept. Sessioning
can store it and compare it, but can't look inside it. Identities are immutable
and never reused, so a stale reference can never point to a new member.
A session has an identity and a token, and they do different jobs. The
identity (`Sessioning.Sessions~5` on the wire) is how other concepts refer to
the session. It is permanent, and because identities are numbered in order,
anyone could guess one. The token is a random secret that the browser sends to
prove it holds the session. So the token is a field of its own (`a unique
Token`), never the identity: knowing a session's identity grants nothing, and
the token can be replaced, for example on refresh, without changing the session
that other concepts refer to.

`a Limits with ...` declares a singleton, giving the concept one `Limits`
record. Startup initializes it before the first request; if it's still missing,
the app doesn't start. `an optional Limits` allows zero or one.

A singleton can also be a subset. In the forum, Hosting declares `a set of
Forums` and `a Hosted Forum`. From startup on, exactly one forum is the hosted
one. That names a single member; it doesn't limit `Forums` itself. Limiting
`Forums` to one member is up to the actions.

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
stages. A singleton, or a set field (section 6), uses a value type instead
(`a Theme`).

The same line declares both a field and a type. Each task has a `stage` field of
type `Stage`, named after its type like any field, and `Stage` can appear in
signatures (`getTasks() : many (Task, stage: Stage)`). Writing a name changes
the field's name (`a workflow Stage that is Open or Closed`). Other concepts and
compositions see a task's stage only through a query that returns it.

`a set of Done Tasks with` adds fields that only done tasks have: `doneAt` is
required while a task is Done and removed when it leaves Done.

`seq` makes order part of the state, controlled by actions (such as appending
or moving one task before another). A `set` is unordered; the engine doesn't
track any hidden order for it.

## 4. Plain subsets

```text
concept Noting [Author, Learner]

state
  a set of Notes with
    an Author
    a Learner
    a Body
    a Status that is Open, Resolved, or Archived

  a set of Disclosed Notes
```

`Disclosed Notes` is a plain subset: a membership mark independent of `Status`.
A note can be Resolved and Disclosed, or Open and not Disclosed.

| When | Write |
| --- | --- |
| every member is in exactly one of several states | a classification |
| a mark that may or may not apply | a plain subset |
| several marks in any combination | several plain subsets |
| two independent dimensions | two classifications (a Stage and a Priority) |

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
  flag(reporter: User, Target, Reason, at: Time) : (Flag)
    refuses FlagAlreadyExists when the reporter already has an open flag on the target
```

A `unique` line does two jobs. The build generates
`find_open_by_reporter_and_target`, an index-backed lookup that returns at most
one flag. At every commit, the line also acts as a safety net: the engine checks
the rows the request changed. If an action breaks uniqueness, the whole request
rolls back and the client gets an internal error with a trace id.

The engine never makes anything unique by itself. The `flag` action keeps
the rule by using the lookup and refusing with `FlagAlreadyExists` if an open flag
already exists.

Where the `unique` line sits says what kind of rule it is. On a set, it defines
a key, like `a unique Username` on Users or `unique user and item` on Bookmarks.
That is structural: at most one row per key, and code uses the lookup to find
that row.

On a stage or a subset, it states a policy about members while they are in it,
such as at most one open flag per reporter and target. Once a moderator
dismisses a flag, the reporter can flag the same target again, and the dismissed
flags stay.

A key counts only when all of its fields are present, so two flags without a
reporter never collide. Uniqueness holds for the state a request leaves when it
commits. Two rows can briefly share a key (for example, while swapping two
values), though a lookup made while the duplicate exists faults. Values are
compared with their value type's own equality. If `Username` ignores case, `Ada`
and `ada` are the same key, while each account still shows its name as typed.

In the forum, every `unique` line except one is a key on a set, and Flagging's
is the only policy. Leaving a policy rule to the actions alone would lose the
index behind the lookup and the commit check that catches a future action that
forgets the rule. A separate section for policies would add syntax for a single
case, so uniqueness stays in the state.

## 6. Relationships

Data about a member of another concept, or about a pair of members, takes one of
three shapes. Each has a different cost in the engine.

**Data about one outside member goes on the parameter's set.**

```text
concept Tagging [Target]

state
  a seq of Tags with
    a unique Name

  a set of Targets with
    an applied seq of Tag
```

`Target` is a parameter, so `Targets` holds outside identities. Every target
that Tagging's state mentions has a row there (commit check 1), with its applied
tags in order, possibly none. Each row is keyed by the target's identity, so no
new identity is created and finding a target's row needs no index. Writing
`a seq of TagLists with a unique Target` instead would give each list an unused
identity and require an index to find it.

Tagging knows nothing about a target itself: `Targets` holds the target's
identity and what Tagging records about it. Because every target Tagging's
state mentions is in `Targets`, a required field there applies to all of them.
If only some targets have a value, make the field `optional`, or put it on a
subset that Tagging defines when the membership means something, such as `a set
of Locked Targets with a lockedAt Time` for targets whose tags can no longer
change.

**A relationship gets its own set, one row per pair, when a member can have any
number of them.**

```text
concept Bookmarking [User, Item]

state
  a set of Bookmarks with
    a User
    an Item
    a savedAt Time
    unique user and item
```

A user can bookmark any number of items, so each bookmark is a row of its own,
with its own identity, keyed by the user and the item. Kept as a list inside the
user's row instead, every new bookmark would rewrite the whole list. A
relationship also gets its own set when something refers to it, when it has
stages or an order of its own, or when the same pair can occur twice, like a
flag filed again after a dismissal.

**When each owner has only a few entries and nothing refers to them on their
own, keep them inside the owner's row, as a set field with its own fields.**

```text
concept Grading [Learner, Item, Criterion]

state
  a set of Grades with
    a Learner
    an Item
    a Stage that is Draft, Released, or Excused
    a set of Criteria (Criterion) with
      a Points
    unique learner and item

  a set of Released Grades with
    a releasedAt Time
```

`a set of Criteria (Criterion) with a Points` gives each grade a short list of
entries: the points for each criterion. The points belong to the grade and
criterion pair, so the same criterion can have 8 points on one grade and 6 on
another. The entries live inside the grade's row and have no identity of their
own: nothing else can refer to one entry, you always reach it through its
grade, and removing a grade removes its entries.

`(Criterion)` names the member type explicitly. The default rule just strips a
trailing `s` from the set's name (`Grades` holds `Grade`), which doesn't work
for `Criteria`. `unique learner and item` allows at most one grade per learner
and item.

Because the entries are part of the grade's row, changing one writes the whole
row to the journal. That's fine for a handful of criteria per grade, and it's
why a relationship a member can have any number of, like bookmarks, gets its
own set instead.

## 7. Commit checks

At every commit, the engine checks what the request changed:

1. every member the state refers to is in its set
2. required fields are present, including a stage's fields and a singleton
3. a field typed by a subset holds a member of that subset
4. uniqueness holds

If any check fails, the transaction rolls back with an error naming the
declaration. The engine doesn't repair anything; the request just fails.
`Rule:` lines are prose for human readers and aren't checked by the engine.
Derived values (an average, a count) belong in queries rather than state.

## 8. What SSF doesn't promise

The four commit checks are all the engine promises about state. Several common
rules stay with the actions, with a `Rule:` line for readers.

- **A reference that must share an owner.** In `a set of ReadPositions with a
  User, a Room, a lastRead Message`, nothing stops the message from belonging
  to a different room.
- **Ranges that must not overlap.** Two reservations for the same room, from
  10:00 to 12:00 and from 11:00 to 13:00, satisfy every declaration.
- **Counts and quorums.** "Approved after two of three approvers sign" is up
  to an action deciding when to move a request to Approved. Because a stage's
  fields go away when a member leaves that stage, signatures that must outlive
  Pending belong outside it.
- **The shape of a graph.** Nothing stops a version from being its own
  ancestor, or a reply's parent from being in another conversation. Actions
  keep a tree a tree, for example by only ever attaching to existing nodes.
- **Sums that must balance.** Every posting in a ledger transfer can be valid
  even if the transfer as a whole doesn't sum to zero.
- **A list without repeats.** In a ranked ballot, `a choices seq of Candidate`
  can list the same candidate twice.
- **One subset inside another.** If every trusted user must also be verified,
  the actions have to maintain that rule. Revoking verification without
  removing trust will still commit.
- **Identities for computed things.** The occurrences of a recurring event
  have no identity until a concept stores them.

Two small extensions would cover the most common of these: a reference that
must share an owner with another field, and uniqueness across several stages of
one classification (at most one Held or Confirmed reservation per room and
slot). We're leaving both out to keep SSF minimal yet useful, and we'd add one
only if real concepts keep needing it.

## 9. Tempting mistakes

These examples come from concepts in commons, written before the current rules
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
Date` means "accepted". Written as a stage field (`a set of Closed Editions
with a closedAt Time`), the field is required in that stage and absent outside
it, and the engine checks that at every commit.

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
prose. Putting the fields on the parameter's set expresses the same thing in
the structure: `a set of Users with a DisplayName, a Bio`. Tagging's `Tagged`
entries, one per target, are the same case.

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
the browser sends the session's own identity. Because identities are permanent
and sequential on the wire, a client can guess them. Making the credential a
value (`a unique Token`) lets you replace it without changing the identity
other concepts hold.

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
| `a set of Targets with an applied seq of Tag` (where Target is a parameter) | `Targets ⊆ Target`, `applied: Targets → seq of Tag` | keyed by another concept's identities; none new |
| `a set of Criteria (Criterion) with a Points` | `criteria ⊆ Grades × Criterion`; `points: criteria → Points` | points is total on the pairs in `criteria` (an optional field would be partial) |
| `unique reporter and target` in Open Flags | | `(reporter, target)` is injective on the Open flags where both are present |
| `a Limits with ...` | `Limits` | exactly one member |

In first-order terms, the Flagging rule is

```text
all f, g in Open | f.reporter = g.reporter and f.target = g.target implies f = g
```

which is how you'd write it in Alloy. A state declaration is close to an Alloy
signature with facts, except that Alloy reasons about every possible state
while the engine checks the single state it has at each commit.

### SQL

Tasking and Flagging as tables:

```sql
CREATE TABLE tasks (
  id       BIGINT PRIMARY KEY,          -- the identity
  position BIGINT NOT NULL UNIQUE,      -- seq: the order is data, kept 0..n-1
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
cascades on delete when the grade is removed. A singleton is a one-row table; a value type
is closest to a SQL `DOMAIN`.

### MongoDB

A set maps to a collection, with a plain subset stored as a boolean flag; a
parameter's set is a collection whose `_id` is the other concept's id. A
classification becomes an enum field, and a stage's own fields appear only on
documents in that stage. Fields on a set field become an embedded array of
`{criterion, points}`; uniqueness inside a stage uses a unique index with a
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
foreign key to a separate table of done tasks.
  Because non-reuse of identities is a property of history rather than a single
  state, no table constraint can capture it.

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
    fn finish(&self, tx: &mut Tx<'_>, task: TaskId, at: values::Time)
        -> Result<(), FinishRefusal>;
    // assign, cancel
}
```

For the other examples, the generated code follows what their state
declares. Flagging gets
`find_open_by_reporter_and_target`, an index lookup that returns at most one
flag because the key is unique. Noting gets `disclosed_notes()` with `add`,
`remove`, and `contains`. Grading's `criteria` field becomes a map from
Criterion to `{ points }`. Sessioning's Limits is a required input when the
state is initialized at startup.

You write two things: a `values` module for the value types, and
implementations of `Actions` and `Queries` for the action and query bodies.
Because a done task's `doneAt` lives inside the `Done { done_at }` enum
variant, finishing a task is a single
`set_stage(task, TaskStage::Done { done_at: at })` call. Queries receive
read-only access, so a query that tries to write won't compile. An action can
refuse only with the codes its spec lists.
