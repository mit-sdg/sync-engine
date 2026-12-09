# SSF proposal

Following up on the group meeting, here is my SSF proposal. Three things changed
since the meeting: classifications are now written `a Stage that is Open, Done,
or Canceled`, and SSF no longer has containment sentences or stages inside
stages.

Every example below is a complete concept the checker accepts, trimmed to the
parts that matter. The last two sections cover SSF as relations (with SQL and
MongoDB equivalents) and the Rust code the build generates.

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
field takes its type's name with a lowercase first letter (`username`), unless
you give it one (`a reporter User`). `unique` means no two users can share a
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
Credentials are values, not identities. The browser holds a `Token`, and the
session's identity never leaves the server. That lets you replace a token without changing
an identity other concepts hold.

`a Limits with ...` declares a singleton, giving the concept one `Limits`
record. Startup initializes it before the first request; if it's still missing,
the app doesn't start. `an optional Limits` allows zero or one.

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
declared in a top-level set's or seq's block, so there are no stages inside
stages. A singleton or a set field uses a value type instead (`a Theme`).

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
  flag(reporter: User, Target, Reason) : (Flag)
    refuses FlagAlreadyExists when the reporter already has an open flag on the target
```

A reporter can have at most one open flag per target. Once a moderator
dismisses it, the reporter can flag the same target again; the dismissed flags
stay.

The `flag` action keeps the rule. It looks for an existing open flag and
refuses if there is one. The engine doesn't de-duplicate anything. It
keeps an index for that lookup and checks at each commit that the rule still
holds. If an action ever breaks it, the whole request rolls back and the client
gets an internal error with a trace id.

## 6. Fields on a set field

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

`a set of Criteria (Criterion) with a Points` gives each grade its own points
for each criterion. The points belong to the pair (this grade, that
criterion), so the same criterion can have 8 points on one grade and 6 on
another. Removing a grade removes its criterion points with it.

`(Criterion)` names the member type explicitly, because the default rule just
strips a trailing `s` from the set's name (`Grades` holds `Grade`), which
doesn't work for `Criteria`. `unique learner and item` allows at most one grade
per learner and item.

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

Containment sentences are gone. Earlier drafts let you write `a Trusted User
is Verified` to keep one subset inside another; nothing in commons used one, so
a rule like that now belongs to the actions, or to a `Rule:` line.

## 8. SSF as relations

A concept's state is a set of finite relations; each declaration introduces a
relation and a constraint:

| SSF | Relation | Constraint |
| --- | --- | --- |
| `a set of Tasks` | `Tasks`, a set of identities | identities are never reused |
| `a Title` | `title ⊆ Tasks × Title` | a total function on Tasks |
| `an optional Assignee` | `assignee ⊆ Tasks × Assignee` | a partial function |
| `a seq of Tasks` | `position: Tasks → 0..n−1` | a bijection: one place per task |
| `a Stage that is Open, Done, or Canceled` | `Open, Done, Canceled ⊆ Tasks` | a partition: disjoint, covering |
| `a set of Done Tasks with a doneAt Time` | `doneAt ⊆ Done × Time` | total on Done, empty elsewhere |
| `a set of Disclosed Notes` | `Disclosed ⊆ Notes` | none |
| `a set of Criteria (Criterion) with a Points` | `points ⊆ Grades × Criterion × Points` | a function on (grade, criterion) pairs |
| `unique reporter and target` in Open Flags | | `(reporter, target)` is injective on Open |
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

A plain subset maps to a boolean column or a separate table of ids. Fields on a
set field become a table with primary key `(grade, criterion)` that cascades on
delete when the grade is removed. A singleton is a one-row table; a value type
is closest to a SQL `DOMAIN`.

### MongoDB

A set maps to a collection, with a plain subset stored as a boolean flag. A
classification becomes an enum field whose stage-specific fields are omitted
outside that stage. Fields on a set field become an embedded array of
`{criterion, points}`; uniqueness inside a stage uses a unique index with a
`partialFilterExpression`. MongoDB doesn't enforce the remaining invariants
(that `doneAt` is present when the stage is Done and absent otherwise, or that
ids refer to existing members), so application code has to check them.

### Not a bijection

The mapping only goes one way:

- Every SSF state declaration has one relational reading; different meanings
  produce different schemas.
- Most SQL or MongoDB schemas have no SSF form. SSF can't express foreign keys
  between concepts, cascades across them, composite natural keys used as
  identity, arbitrary `CHECK` constraints and triggers, or a column that's null
  for no stated reason. SSF leaves these out on purpose: a concept refers to
  another concept's members only by opaque identity, and nothing in its state
  can constrain another concept.
- Some SSF constructs require several SQL features, or no SQL feature can
  express them. A seq needs a position column that code keeps dense. Enforcing
  that stage fields exist in their stage and nowhere else takes a `CHECK` per
  stage, while a field typed by a subset (`a Done Task`) needs a trigger.
  Because non-reuse of identities is a property of history rather than a single
  state, no table constraint can capture it.

SSF is a logical model, closer to an entity-relationship model with sum types
than to a storage format. SQL and MongoDB are two ways you could store it,
though the engine uses neither: it keeps the relations in memory, checks the
constraints at commit, and writes each commit's changes to a journal.

## 9. Generated Rust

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

The other concepts add what their state declares. Flagging gets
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

## Open questions

- Should uniqueness that's a policy (one open flag per reporter and target)
  stay in the state, move to its own section, or be left to the actions?
- When does a relationship need its own identity (Bookmarks with an id), and
  when is it just fields on a pair (Grading's points)?
