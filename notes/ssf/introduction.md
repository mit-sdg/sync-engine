# SSF Proposal

In this document I discuss the syntax and semantics for the proposed SSF (the
document is self-contained and doesn't assume the old syntax). The examples in
sections 1–6 are snippets of complete concept files that the engine compiles;
the full files are in [examples.md](examples.md). Beyond SSF itself, I cover
what SSF doesn't promise and some tempting modeling mistakes, with examples from
commons; how SSF reads as relations and compares with SQL and MongoDB; and what
the engine generates from a spec.

## 1. Sets and fields

```text
concept Authenticating

state
  a set of Users with
    a unique Username
    a PasswordVerifier
```

`a set of Users` declares a collection of members, each with an
engine-generated identity. Each line under `with` is a field, required unless
`optional`. A field is named after its type with a lowercase first letter
(`username`), unless you name it yourself (`a reporter User`). `unique` means
no two users can share a username (more on that in section 5).

SSF has no built-in primitive types: `Username` and `PasswordVerifier` are both
value types. The concept's implementation decides what they are (text, an
scrypt hash) and when two are equal; what each one must support follows from
how the actions and queries use it. A misspelled type isn't defined anywhere,
so the build would produce an error.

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

A session has an identity and a token. The identity (`Sessioning.Sessions~5` on
the wire) is how other concepts refer to the session. It's permanent and not
secret (identities are numbered in order). That's why Sessioning needs a
separate secret token, which can also be replaced without changing the
session's identity. The state keeps only the token's hash, so reading it isn't
enough to sign in.

`a Limits with ...` declares a singleton, giving the concept one `Limits`
record. The app sets it when it starts, before the first request – if it's
still missing, the app doesn't start (its starting value is an input to the
app's startup). A singleton can also be truly optional (`an optional Limits`)
for a concept that can run without it (e.g., if sessions could run without a
configured lifetime).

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
`Tasks` so every task is in exactly one stage. Each value names a subset (`Open
Tasks`, `Done Tasks`, `Canceled Tasks`). A classification can only be declared
directly in a top-level set or seq, so there are no nested stages.

The same line declares both a field and a type. Each task has a `stage` field
of type `Stage`, named after its type like any field, and `Stage` can appear in
signatures (`getTasks() : many (dueAt: Time, Stage)`). You can give them a
custom name too (`a workflow Stage that is Open or Closed`).

`a set of Done Tasks with` adds fields that only done tasks have: `doneAt` is
required while a task is Done and removed when it leaves Done (i.e., deleted
from state).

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

  an optional Pinned Note
```

`Disclosed Notes` is a plain subset: a membership mark independent of `Status`.
A note can be Resolved and Disclosed, or Open and not Disclosed.

`an optional Pinned Note` is a singleton subset: at most one note is the pinned
one. It names a member; it doesn't limit how many notes there are. Without
`optional`, exactly one note would have to be pinned from the moment the app
starts.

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
lookup that returns at most one flag. Second, at every data commit, the line
also acts as a safety net: the engine checks the rows the request changed. If
an action breaks uniqueness, the whole request rolls back and the client gets
an internal error with a trace id.

On a stage or a subset, uniqueness is a policy about members while they are in
it, such as at most one open flag per reporter and target. Once a moderator
dismisses a flag, the reporter can flag the same target again, and the
dismissed flags stay.

To decide whether two keys are equal, the engine uses the value type's own
equality. If `Username` ignores case, `Ada` and `ada` are the same key.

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
would go in an `optional` field, or on a subset Tagging defines (e.g., `a set
of Locked Targets with a lockedAt Time`).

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
in `Bookmarks`, with its own identity, keyed by the user and the item.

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

`a set of Criteria (Criterion) with a Score` gives each grade its own score for
each criterion. The points belong to the grade and criterion pair, so the same
criterion can have 8 points on one grade and 6 on another. Removing a grade
removes its criterion points along with it.

`(Criterion)` names the member type explicitly. The default rule just strips a
trailing `s` from the set's name (`Grades` holds `Grade`), which doesn't work
for `Criteria`. If the name has no final `s` to strip, the checker reports an
error and asks you to name the member type.

The engine records every change to the state in a journal, and it writes each
changed row in full. Since a grade's scores live inside the grade's row,
changing a single score writes the whole grade again, scores and all. That's
cheap for a handful of criteria, but the cost adds up as a collection grows,
which is why bookmarks get a set of their own.

## 7. Commit checks

At every commit, the engine checks what the request changed:

1. every member the state refers to is in its set
2. required fields are present, including a stage's fields and a singleton
3. a field typed by a subset holds a member of that subset
4. uniqueness holds

If any check fails, the whole flow rolls back with an error naming the
declaration. The engine doesn't repair anything; the request just fails.
`Rule:` lines are prose for human readers and aren't checked by the engine.
Derived values (an average, a count) belong in queries rather than state.

## 8. What SSF doesn't promise

SSF is intentionally avoiding being a rich state language that can promise a
lot, such as:

- Arithmetic (e.g., reservation times don't overlap, or sums must net out to
  zero)
- The shape of a graph (e.g., in the Conversing concept, whether threads make
  up a real tree or not)
- An ordered set (i.e., `seq` but with unique elements) – this can be done with
  a `set` and an index field.
- One subset inside another. If every trusted user must also be verified, the
  actions have to keep that rule; revoking verification without removing trust
  still commits.
  - Note: In an earlier draft I supported subset check in SSF like `Trusted
    User is Verified User` but decided to drop this as it's rarely used but
    adds new syntax to SSF.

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

In first-order terms, the Flagging rule is

```text
all f, g in Open | f.reporter = g.reporter and f.target = g.target implies f = g
```

A state declaration is close to an Alloy signature with facts, except that
Alloy reasons about every possible state while the engine checks the single
state it has at each commit.

### SQL & NoSQL

Every SSF state can be translated to SQL. A set or seq becomes a table keyed by
the identity (a seq adds a position column), a field becomes a column that can
be null only if it's `optional`, and a classification becomes a column limited
to its values, with each stage's fields required exactly in that stage. A plain
subset becomes a boolean column or a table of ids, entries inside a member's
row (Grading's criteria) become a table keyed by the owner and the entry, and
`unique` becomes a unique index, limited to the stage or subset it's declared
on. MongoDB works the same way with collections and documents, and entries
inside a row become an embedded array. What MongoDB can't check is references:
nothing makes sure an id refers to an existing member (checks 1 and 3 in
section 7), so application code has to.

The translation isn't a bijection, though. Different SSF declarations give
different schemas, but most SQL or MongoDB schemas have no SSF form: foreign
keys and cascades between concepts, natural keys used as identities, arbitrary
`CHECK` constraints and triggers, or a column that's null for no stated reason.
SSF leaves these out on purpose, since a concept refers to another concept's
members only by opaque identity. And some of SSF doesn't fit a table constraint
at all: identities are never reused, which is a property of history, not of a
single state.

So SSF is a logical model, closer to an entity-relationship model with sum
types than to a storage format. SQL and MongoDB are two ways to store it,
though the engine uses neither: it keeps the state in memory, checks it at
every commit, and writes each commit's changes to a journal.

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
subset. Grading's `criteria` field becomes a map from Criterion to `{ score }`.
Sessioning's Limits is a required input when the state is initialized at
startup.

You write two things: a `values` module for the value types, and
implementations of `Actions` and `Queries` for the action and query bodies.
For Tasking, abridged:

```rust
// values.rs: what each value type is
pub use engine::Time;               // Tasking's Time is the engine's clock time

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Title(pub String);

impl Wire for Title {                // how a title is written on the wire and in the journal
    fn shape() -> Shape { Shape::Text }
    fn encode(&self, cx: &WireCx) -> Value { self.0.encode(cx) }
    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput> {
        String::decode(value, cx).map(Self)
    }
}
```

```rust
// mod.rs: the action and query bodies
pub struct Tasking;

impl Actions for Tasking {
    fn add(&self, tx: &mut Tx<'_>, title: values::Title, due_at: values::Time) -> TaskId {
        tx.tasks().append(Task { title, assignee: None, due_at, stage: TaskStage::Open })
    }

    fn finish(&self, tx: &mut Tx<'_>, task: TaskId) -> Result<(), FinishRefusal> {
        let done_at = tx.now();
        let mut tasks = tx.tasks();
        if !tasks.get(task).is_some_and(|row| matches!(row.stage(), TaskStage::Open)) {
            return Err(FinishRefusal::NotOpen);
        }
        tasks.set_stage(task, TaskStage::Done { done_at });
        Ok(())
    }
    // assign, cancel
}

impl Queries for Tasking {
    fn get_tasks(&self, tx: &ReadTx<'_>) -> Vec<GetTasksRow> {
        let tasks = tx.tasks();
        tasks.iter()                // in the seq's order
            .filter_map(|task| Some(GetTasksRow { task, stage: tasks.get(task)?.stage().kind() }))
            .collect()
    }

    fn get_task(&self, _: &ReadTx<'_>, task: TaskView<'_>) -> GetTaskRow {
        GetTaskRow {
            title: task.title().clone(),
            assignee: *task.assignee(),
            due_at: *task.due_at(),
            stage: task.stage().kind(),
        }
    }

    fn get_done_at(&self, _: &ReadTx<'_>, task: TaskView<'_>) -> Option<values::Time> {
        match task.stage() {
            TaskStage::Done { done_at } => Some(*done_at),
            _ => None,
        }
    }
}
```

Since a done task's `doneAt` lives inside the `Done { done_at }` enum variant,
finishing a task is a single `set_stage` call, with the current time from
`tx.now()`. A query that's given a task receives the task's row: generated code
looks it up first, and a task that doesn't exist gets `TaskNotFound` without
the query running. Queries receive read-only access, so a query that tries to
write won't compile. An action can refuse only with the codes its spec lists, and
actions and queries reach only their own concept's state: anything about another
concept comes in through their inputs.
