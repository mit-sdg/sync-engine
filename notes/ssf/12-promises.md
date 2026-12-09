# What state promises

> **Changed 2026-12-09, after the group meeting:** there are four promises; "containment holds" was removed with containment sentences. See [README](README.md).

## Five promises

A State declaration makes promises that hold **at every moment**, not only
when something is added.

| Promise | In short |
| --- | --- |
| 1. A plain set holds everything of its type | Every member the state mentions is in its set, with that set's fields. |
| 2. Required fields are present | Every member has every field not marked `optional`, including a value for each classification and the fields of the stage it is in. A plain singleton exists. |
| 3. A subset-typed field holds subset members | A field typed `a Done Task` holds only tasks that are in `Done Tasks`, always. |
| 4. Containment holds | `a Trusted User is Verified`: every trusted user is also verified. |
| 5. Uniqueness holds | `a unique Email`, `unique item and voter`: no two members share the value or combination. |

## Promise 1: a plain set holds everything of its type

```text
concept Polling [Voter]

a set of Items with
  a Title

a set of Votes with
  an Item
  a Voter
```

The promise: every Item a Vote mentions is in `Items` and has a title.

| Step | Action | State | Promise |
| --- | --- | --- | --- |
| 1 | create item i1, "Lunch?" | Items: i1 | holds |
| 2 | Ari votes on i1 | Votes: v1 → i1 | holds |
| 3 | delete i1 | Items: (empty); Votes: v1 → i1 | **broken** |

After step 3, v1 points at an item that no longer exists. To keep the promise,
`delete` must also remove i1's votes, or refuse while votes exist.

## Promise 1 with an external type

A plain set of an external type, with fields, promises those fields for every
member of that type the concept mentions:

```text
concept Vouching [User]

a set of Users with
  a Reputation

a set of Vouches (Vouch) with
  a sponsor User
  a candidate User
```

| Step | Action | Promise |
| --- | --- | --- |
| 1 | give Ari reputation 10 | holds |
| 2 | Ari vouches for Bo, who has no reputation | **broken** |

After step 2, Bo is a User in the state with no reputation. There are two ways
out:

- the vouch action also gives Bo a reputation; or
- the author meant that only some users have a reputation, which is a subset:

  ```text
  a set of Rated Users with
    a Reputation
  ```

## Promise 2: required fields are present

```text
a set of Posts with
  a Title
  an optional Subtitle
```

Every post has a title, at every moment. A post may lack a subtitle.

The same promise covers classifications and stage fields:

```text
a set of Notes with
  a Status is Open, Resolved, or Archived
a set of Resolved Notes with
  a resolvedAt Time
```

Every note has a status, and every resolved note has a `resolvedAt`. When a
note leaves Resolved, its `resolvedAt` goes with it ([Classifications](05-classifications.md)).

## Promise 3: a subset-typed field holds subset members

```text
concept Reviewing [Reviewer]

a set of Tasks
a set of Done Tasks

a set of Reviews with
  a Done Task
  a Reviewer
```

The promise: every review's task is done, always.

| Step | Action | Promise |
| --- | --- | --- |
| 1 | finish t1 | holds |
| 2 | Ari reviews t1 | holds |
| 3 | reopen t1 | **broken** |

After step 3, review r1 holds a task that is no longer done. There are two
ways out:

- `reopen` removes the task's reviews, or refuses while reviews exist; or
- the author meant "you can only review a task *when* it is done". That is a
  plain `a Task` in the state, plus a condition on the review action:

  ```text
  a set of Reviews with
    a Task
    a Reviewer
  ```

  with the review action's condition `where task is in Done Tasks`.

The same break happens without `reopen`: any action that takes t1 out of
`Done Tasks` breaks it.

## Promise 4: containment holds

[Sets, subsets, and containment](04-subsets.md) describes containment in full. In short:

```text
a Trusted User is Verified                 ← every trusted user is verified
```

| Step | Action | Promise |
| --- | --- | --- |
| 1 | verify Ari, then trust Ari | holds |
| 2 | trust Bo, who is not verified | **broken**: Bo is Trusted but not Verified |

"Exactly one stage at a time" is not a separate promise. A classification is a
single field, so a member cannot be in two stages, and a missing value is
Promise 2.

## Promise 5: uniqueness holds

[Uniqueness](07-uniqueness.md) describes it in full. In short:

```text
a set of Accounts with
  a unique Email
```

| Step | Action | Promise |
| --- | --- | --- |
| 1 | register Ari with ari@mit.edu | holds |
| 2 | register Cy with ari@mit.edu | **broken**: two accounts share the email |

Within a flow, a swap of two unique values is fine; only the committed state
is checked.

## Engine side: promises are checked at commit

Today nothing checks these promises; the SSF reference calls them "an
obligation on the actions, which tooling cannot check". The engine now sees
every write, so it checks them **when each flow commits**, looking only at the
rows that flow changed:

| What changed in the flow | What the engine checks |
| --- | --- |
| A reference was added or changed | It points to a member of the set it names (Promises 1 and 3). |
| A member was removed | Nothing still refers to it. |
| A member was taken out of a subset | No subset-typed field still holds it (Promise 3). |
| A member was added or changed, or changed stage | Every required field is present, including the new stage's fields (Promise 2). |
| A member left a stage or a subset | No subset-typed field still holds it (Promise 3). |
| A member joined or left a subset | Every containment sentence about it holds (Promise 4). |
| A member was added, changed a unique value, or moved into a stage | No other member shares its unique values (Promise 5). |

If any promise breaks, the flow rolls back and the error points at the
promise:

```text
reopen removed t1 from Done Tasks, but Review r1 still holds it
  (Reviews: "a Done Task")
```

```text
delete removed Item i1, but Vote v1 still refers to it
  (Votes: "an Item")
```

```text
vouch added User Bo, who has no Reputation
  (Users: "a Reputation")
```

**Cost.** The cost is a few index lookups per changed row. It depends on how
much a flow writes, not on how much data exists. To find quickly what still
refers to a member, the engine builds a reverse index for each reference field
automatically.

**Always on.** The checks run in production too, not only in development and
tests. An inconsistent state in production is worse than a failed request.

**No automatic cleanup.** The engine never removes votes or reviews by itself
to keep a promise. The action must do it, or refuse. Automatic cleanup would be
behavior nobody wrote down.

## The meanings stay

- A plain set holds everything of its type.
- A subset-typed field is a permanent promise.

Both are kept as they are. With the engine checking them, the meaning is no
longer silent: the first test that breaks a promise fails, and the error names
the declaration.

This also settles the disagreement in the team's thread:

- **Expressiveness stays:** a subset-typed field can still say what it says.
- **Surprises surface:** an author who meant "only when it is done" finds out
  the first time a test reopens a reviewed task.
- **Later:** once action branches are formal, Alloy-style counterexamples could
  find these surprises before anything runs.
