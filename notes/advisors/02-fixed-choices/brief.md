# Advisory brief: fixed choices in action and query signatures

You are advising on the design of a small specification language. Read this
whole brief, then answer directly in your reply.

Everything you need is in this brief. Do not read any other file, run other
commands, or search. This is analysis only: do not edit, create, or delete any
files, and do not write code.

---

## Background

### Concept design

Concept design structures software as independent **concepts**. Each is a
self-contained unit of state and behavior with one purpose, such as
Authenticating, Commenting, Voting, or Grading. A concept never refers to
another concept's state.

Concepts are composed by **reactions**: rules of the form "when this action
happens, read some state, then invoke these actions". Reactions, and HTTP
endpoints, are written in a separate composition language that is not yet
designed. Clients reach the application over HTTP with JSON.

Each concept has a **specification**: a purpose, a principle (a short
scenario), state, actions, and queries.

- **An action** has named inputs and outputs, conditions, and can **refuse**
  with a named code (for example `COMMENT_NOT_FOUND`).
- **A query** reads state and returns rows.

The provisional signature syntax looks like this:

```text
retract (comment: Comment, author: Author) : returns (comment: Comment)
_for (target: Target) : many (comment: Comment, author: Author, content: Content)
```

The overall specification format is still to be redesigned, so treat spellings
as provisional. The question here is about meaning.

A new engine, written in Rust, executes these specifications. Concept action
bodies are written in Rust. The engine owns all state, and checks structural
promises about the state when each transaction commits.

### The state notation (SSF)

State is written in an English-like relational notation:

```text
concept Vouching [User]

a set of Users with
  a Reputation

a set of Verified Users with
  a verifiedOn Time

a set of Vouches with
  a sponsor User
  a candidate User
```

How to read it:

- **Parameters.** `[User]` is a type parameter supplied by the application.
- **Sets and fields.** `a set of Users with …` declares a set and its fields.
  `a Reputation` is a field named `reputation` of type `Reputation`.
- **Subsets.** Two capitalized words make a subset: `Verified Users` is a
  subset of `Users`. A subset is always named by one qualifier plus its
  top-level set.
- **Value types.** A capitalized name that is not a set or a parameter, such
  as `Reputation` or `Time`, is an opaque value type. The Rust implementation
  chooses its representation; there are no built-in primitives.

### Decisions already made (not open for discussion)

1. **There are no enumerations.** Classifications are subsets. Before:

   ```text
   Status is OPEN or DONE

   a set of Tasks with
     a Status
   ```

   After:

   ```text
   a set of Tasks
   a set of Open Tasks
   a set of Done Tasks
   ```

2. **Stage sentences.** A sentence `a S is A, B, or C` says every member of S
   is in **exactly one** of the subsets A, B, C. A sentence with one
   alternative, `a S is A`, says every member of S is in A. A sentence
   constrains only its subject. The engine checks these at commit.

   ```text
   a set of Grades with
     a Score
   a set of Draft Grades
   a set of Released Grades with
     a releasedOn Time
   a set of Excused Grades with
     a Reason

   a Grade is Draft, Released, or Excused
   ```

   Each stage can carry its own required fields.

3. **Subsets are not types in action signatures.** An action takes the set's
   type, and membership is a condition:

   ```text
   vouch (sponsor: User, candidate: User)
     where sponsor is in Verified Users
   ```

   This is because membership is state that changes over time. A subset in a
   signature would be a runtime check disguised as a type, and it would bring
   subtyping into the composition language.

4. **Values crossing concepts are matched by type equality, inferred from
   compositions.** When a reaction passes one concept's `Title` into another
   concept's `Message`, the build checks that their Rust representations are
   identical.

5. **The lead designer's principle:** keep the language minimal, with a few
   simple primitives, while making it very pleasant to use. Prefer extending
   an existing form over adding a keyword, and avoid arbitrary limits.

### Data from the largest real application (55 concept specifications)

- It declares only **one enumeration**, `Method is COMPETENCY or POINTS`, used
  in two concepts.
- It passes choices around as **plain strings** whose allowed values the
  specification never states:

  | Field | Times used |
  | --- | --- |
  | `status: String` | 22 |
  | `kind: String` | 18 |
  | `scope: String` | 12 |
  | `method: String` | 7 |
  | `role: String` | 5 |
  | `visibility: String` | 3 |
  | `audience: String` | 2 |

- **Most `status: String` occurrences are query outputs** that report which
  stage a member is in, for example:

  ```text
  _getUses (learner: String) : many (use: String, item: String, days: Number, status: String, ...)
  ```

  The state already classifies uses into Applied Uses and Canceled Uses.
- **Roles** in its Roling concept have names and capabilities, and staff
  create them.
- **Its grade items** are either competency-graded, with criteria, or
  point-graded, with a maximum.

---

## The question

With enumerations gone, how should a specification handle **fixed choices**
in signatures?

- **Choosing:** an input that picks one of a few options, such as an upvote
  or a downvote, a stage to move to, or a grading method.
- **Reporting:** an output that says which option applies, such as a use's
  status.

## Tools that already exist

| Choice | Existing tool | Example |
| --- | --- | --- |
| picks a different behavior | separate actions | `upvote (item, voter)` and `downvote (item, voter)`, instead of `vote (item, voter, direction)` |
| picks among things that can be listed, added or renamed | a set, with an identity as the input | `a set of Roles with a Name`; `assign (user: User, role: Role)` |
| is a value from an outside standard | an opaque value type | `a Currency`, `a TimeZone`; the Rust type, possibly a Rust enum, decides what is valid |

Separate actions also fit when stages carry different fields:

```text
a set of Items with
  a Label
a set of Competency Items with
  a Criteria
a set of Point Items with
  a MaxPoints
an Item is Competency or Point

createCompetencyItem (label: Label, criteria: Criteria) : returns (item: Item)
createPointItem (label: Label, maxPoints: MaxPoints) : returns (item: Item)
```

## Options

1. **Only the existing tools.** To report a stage, write one query per stage
   (`_appliedUses`, `_canceledUses`), or let each composition turn
   memberships into status strings itself.

2. **A signature may name a stage group's alternatives**, but only when the
   words match the alternatives of a stage sentence about that member's set:

   ```text
   a Use is Applied or Canceled

   _uses (learner: Learner) : many (use: Use, days: Days, status: Applied or Canceled)
   ```

   As an input, for an action that does the same thing for each choice:

   ```text
   a Note is Open, Resolved, or Archived

   move (note: Note, to: Open, Resolved, or Archived) : returns (note: Note)
   ```

   - Every fixed choice is still the name of a subset; there is never a
     free-standing list of values.
   - Outputs are computed from membership, with nothing extra stored.
   - On the wire, values are strings such as `"applied"`.
   - Inputs are checked at the boundary. The action code still moves the
     member; the engine does not do it automatically.

3. **Free-standing choice lists in signatures**, not tied to state:

   ```text
   _feed (order: Newest or Oldest) : many (...)
   ```

   This also covers choices that have no subsets behind them.

4. **Anything else** you think is better.

Things to consider:

- How do these options interact with decision 3 (no subsets as signature
  types)?
- What do they mean for reactions? For example, a reaction that should respond
  to *any* vote must match both `upvote` and `downvote` under option 1.
- What do they mean for HTTP clients and generated client types?
- What happens to the roughly 70 string-typed choice fields in the real
  application?

---

## What to send back

1. Your recommendation, with reasoning.
2. Risks and failure cases of your recommendation. Be concrete: show a small
   specification where it goes wrong, or reads badly.
3. What you would reject, and why.
4. Any option this brief missed.

Keep the whole answer under about 1,000 words. Use notation examples where they
help. Reply in your response; do not write files.
