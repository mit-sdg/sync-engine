# SSF in one sitting

SSF is how a concept says what it remembers. A concept file has a purpose, a
principle, its state, its actions, and its queries. I'll stick to the state
here. Every example below is a complete concept the checker accepts, cut down
to the parts that matter. The last two sections cover what SSF means as
relations (SQL, MongoDB) and the Rust the build generates.

## 1. Sets, fields, value types

```text
concept Authenticating

state
  a set of Users with
    a unique Username
    a PasswordVerifier
    an Email
```

`a set of Users` declares members. Each user gets an identity from the engine.
Nobody chooses it, and it says nothing about the user. Each line under `with`
is a field, required unless it says `optional`. A field takes its type's name
with a lowercase first letter (`username`), unless you give it one
(`a reporter User`). `unique` says no two users share a username.

There are no primitive types. `Username`, `PasswordVerifier`, and `Email` are
value types. The concept's implementation decides what they are (text, an
scrypt hash) and when two are equal (a username could ignore case). A
misspelled type isn't defined anywhere, so the build reports it.

## 2. Identities, credentials, and one-of-a-kind state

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
can store and compare it, nothing else. Identities never change and are never
reused, so a stale reference can never point to a new member. An identity is
never a credential. The browser holds a `Token`, a value, while the session's
identity stays private. You can replace a token without changing an identity
other concepts hold.

`a Limits with ...` declares exactly one Limits. Startup sets it before the
first request. If it's still missing, the app doesn't start.
`an optional Limits` would mean zero or one.

## 3. Stages: exactly one at a time

```text
concept Tasking [Assignee]

state
  a seq of Tasks with
    a Title
    an optional Assignee
    a dueAt Time
    a Stage is Open, Done, or Canceled

  a set of Done Tasks with
    a doneAt Time
```

`a Stage is Open, Done, or Canceled` is a classification, so every task is in
exactly one stage. Each value gives you a subset (`Open Tasks`, `Done Tasks`,
`Canceled Tasks`). `a set of Done Tasks with` adds fields that only done tasks
have. `doneAt` exists exactly while the task is done, and leaving Done removes
it.

`seq` means the order is part of the state, and actions decide it (append,
move before another). A `set` has no order, and the engine doesn't keep a
hidden one.

## 4. Marks that combine

```text
concept Noting [Author, Learner]

state
  a set of Notes with
    an Author
    a Learner
    a Body
    a Status is Open, Resolved, or Archived

  a set of Disclosed Notes
```

`Disclosed Notes` is a plain subset: a yes-or-no mark separate from the
status. A note can be Resolved and Disclosed, or Open and not Disclosed.

| When | Write |
| --- | --- |
| every member is in exactly one of several states | a classification |
| a mark that may or may not apply | a plain subset |
| several marks in any combination | several plain subsets |
| two independent dimensions | two classifications (a Stage and a Priority) |

## 5. Uniqueness inside a stage

```text
concept Flagging [User, Target]

state
  a seq of Flags with
    a reporter User
    a Target
    a Reason
    a Stage is Open, Upheld, or Dismissed

  a set of Open Flags with
    unique reporter and target

actions
  flag(reporter: User, Target, Reason) : (Flag)
    refuses FlagAlreadyExists when the reporter already has an open flag on the target
```

A reporter can have one open flag per target. Once a moderator dismisses it,
the reporter can flag the same target again, and the dismissed flags stay.

Keeping the rule is the `flag` action's job. It looks for an open flag and
refuses if there is one. The engine doesn't de-duplicate anything. All it does
is keep an index for that lookup and check, at every commit, that the rule
still holds. If an action ever breaks it, the whole request rolls back as a
bug.

## 6. Fields on a relationship

```text
concept Grading [Learner, Item, Criterion]

state
  a set of Grades with
    a Learner
    an Item
    a Stage is Draft, Released, or Excused
    a set of Criteria (Criterion) with
      a Points
    unique learner and item

  a set of Released Grades with
    a releasedAt Time
```

`a set of Criteria (Criterion) with a Points` gives each grade its own points
for each criterion. The points belong to the pair (this grade, that
criterion), so the same criterion can have 8 points on one grade and 6 on
another. Delete a grade and its points go away.

`(Criterion)` names the member type. By default it's the set's name without
its final s (`Grades` holds `Grade`), and you write it out when that's wrong.
`unique learner and item` means one grade per learner per item.

## 7. What the engine checks

At every commit, the engine checks what the request changed:

1. every member the state refers to is in its set
2. required fields are present, including a stage's fields and a singleton
3. a field typed by a subset holds a member of that subset
4. uniqueness holds

If one breaks, the request rolls back with an error that names the declaration.
The engine never fixes state on its own. `Rule:` lines stay prose for people,
and nothing checks them. Derived values (an average, a count) are queries, not
state.

The checker also accepts two forms I left out because nothing in commons needs
them: sentences putting one subset inside another
(`a Trusted User is Verified`), and stages inside stages. We may drop them.

## 8. What SSF means as relations

A concept's state is a set of finite relations, and each declaration is a
relation plus a constraint:

| SSF | Relation | Constraint |
| --- | --- | --- |
| `a set of Tasks` | `Tasks`, a set of identities | identities are never reused |
| `a Title` | `title ⊆ Tasks × Title` | a total function on Tasks |
| `an optional Assignee` | `assignee ⊆ Tasks × Assignee` | a partial function |
| `a seq of Tasks` | `position: Tasks → 0..n−1` | a bijection: one place per task |
| `a Stage is Open, Done, or Canceled` | `Open, Done, Canceled ⊆ Tasks` | a partition: disjoint, covering |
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
signature with facts. The difference is that Alloy reasons about every
possible state, while the engine checks the one state it has at each commit.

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

A plain subset is a boolean column or a table of ids. Fields on a relationship
are a table keyed by the pair (`grade, criterion`) that cascades when the grade
goes. A singleton is a one-row table, and a value type is closest to a `DOMAIN`.

### MongoDB

A set is a collection, and a subset is a flag. A stage is a field with an
enum, and a stage's fields should be missing outside it. Fields on a
relationship become an embedded array of `{criterion, points}`, and uniqueness
inside a stage is a unique index with a `partialFilterExpression`. Everything
else (that `doneAt` is there exactly when the stage is Done, and that ids
point to members) has to be checked in code, because MongoDB won't.

### Is there a bijection?

No. The map goes one way:

- Every SSF state declaration has one relational reading, and different
  meanings give different schemas.
- Most SQL or MongoDB schemas have no SSF form. SSF can't express foreign keys
  between concepts, cascades across them, composite natural keys used as
  identity, arbitrary `CHECK`s and triggers, or a column that's null for no
  stated reason. That's on purpose. A concept refers to another concept's
  members only by opaque identity, and nothing in its state can constrain
  another concept.
- Some SSF meanings need several SQL features, or no SQL feature can express
  them. A seq needs a position column kept dense by code. "Stage fields exist
  exactly in their stage" takes a `CHECK` per stage, and a field typed by a
  subset (`a Done Task`) needs a trigger. "Identities are never reused" is
  about history, not one state, so no constraint captures it.

So SSF is a logical model, closer to an entity-relationship model with sum
types than to a storage format. SQL and MongoDB are two ways to store it. The
engine uses neither. It keeps the relations in memory, checks the constraints
at commit, and writes each commit's changes to a journal.

## 9. What it becomes in Rust

At build time, each `.concept` file becomes a Rust module. Here are simplified
excerpts of what it generates for Tasking:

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
`remove`, and `contains`. Grading's `criteria` field is a map from Criterion to
`{ points }`, and Sessioning's Limits is a required input when the state is
created at startup.

You write two things: a `values` module for the value types, and the bodies of
the actions and queries as implementations of `Actions` and `Queries`. A done
task's `doneAt` lives inside its stage (`Done { done_at }`), so finishing it
is one call, `set_stage(task, TaskStage::Done { done_at: at })`, with no
separate field to forget. Queries get read-only access, so one that tries to
write doesn't compile. An action can refuse only with the codes its spec
lists.

## Open questions

- `a Stage is Open, Done, or Canceled` reads oddly in a sentence. `a Stage that
  is Open, Done, or Canceled` reads better.
- Should uniqueness that's a policy (one open flag per reporter and target)
  stay in the state, move to its own section, or be left to the actions?
- When does a relationship need its own identity (Bookmarks with an id), and
  when is it just fields on a pair (Grading's points)?
