# Classifications

> **Changed 2026-12-09, after the group meeting:** classifications are spelled `a Status that is Open, Resolved, or Archived` (the `is` below is the old spelling), and a classification may only be declared in a top-level set's block, so "Classifications inside a stage" no longer applies. See [README](README.md).

## Classifications: what replaces enumerations

### What an enumeration did

Today's format declares enumerations in a Types block:

```text
Status is OPEN or DONE
```

An enumeration did five jobs:

1. **Classify** a member: a task's status.
2. **One at a time:** a task is OPEN or DONE, never both.
3. **Choose:** an action input picks one option, such as a vote's direction.
4. **Report:** a query output says which option applies, such as a use's
   status.
5. **Name values from outside the concept, or not stored at all:** a currency,
   a sort order.

Commons declares only one enumeration (`Method is COMPETENCY or POINTS`).
Instead, it passes about 70 choices around as plain strings whose allowed
values the specification never states:

| Field | Times used |
| --- | --- |
| `status: String` | 22 |
| `kind: String` | 18 |
| `scope: String` | 12 |
| `method: String` | 7 |
| `role: String` | 5 |
| `visibility: String` | 3 |
| `audience: String` | 2 |

Most `status` uses are query outputs reporting which stage a member is in.

There are no enumerations any more. Jobs 1 to 4 are done by
**classifications**; job 5 by value types ([Value types](02-value-types.md)).

### The form

A classification is a field whose values are subsets. It is declared inside
the set, with the other fields:

```text
concept Noting [Learner]

a set of Notes with
  a Learner
  a Body
  a Status is Open, Resolved, or Archived
  a Visibility is Shown or Hidden

a set of Resolved Notes with
  a resolvedAt Time
```

Every field a note has is visible in `a set of Notes with`.

The line `a Status is Open, Resolved, or Archived` gives three things:

| You get | Example |
| --- | --- |
| a field, with exactly one value per note | note n1 has status Resolved |
| a type usable in signatures | `_notes (…) : many (note: Note, status: Status)` |
| one subset per value | `Open Notes`, `Resolved Notes`, `Archived Notes` |

The subsets are real, so everything subsets give still works:

```text
a set of Resolved Notes with          ← fields only resolved notes have
  a resolvedAt Time

a set of Followups with
  a Resolved Note                     ← a field that must hold a resolved note

resolve (Note)
  refuses NotOpen when the note is not open   ← a refusal on the stage
```

### Declaring a value's subset adds fields to that stage

`a set of Resolved Notes with …` does not create a new subset. `Resolved` is
already a value of `Status`, so the declaration attaches fields to that stage.

A subset whose qualifier is **not** a value is an ordinary, independent plain
subset:

```text
a set of Notes with
  a Status is Open, Resolved, or Archived
a set of Pinned Notes                 ← independent: any note, in any stage, can be pinned
```

Commons' Noting has exactly this case. "Disclosure is independent of working
status", so disclosure stays a plain subset:

```text
a set of Notes with
  a Status is Open, Resolved, or Archived
a set of Disclosed Notes
```

This replaces two of Noting's `Rule:` lines: "every note has one working
status: open, resolved, or archived" and "disclosure is independent of
working status".

### One at a time, by construction

A classification is one field, so a member has one value. Moving between
stages changes that value.

| Step | Action | Result |
| --- | --- | --- |
| 1 | write n1 with status Open | n1 is Open |
| 2 | resolve n1 at 10:00 | n1 is Resolved, resolvedAt 10:00 |
| 3 | write n2 with no status | ✗ commit fails: n2 has no Status |

The bug "released the grade but forgot to remove it from Draft" cannot happen:
there is nothing to forget.

### When to use a classification and when to use a plain subset

| Situation | Use | Example |
| --- | --- | --- |
| every member is in exactly one of several named states | a classification | `a Status is Draft, Released, or Excused` |
| a yes/no mark, where the "no" side needs no name | a plain subset | `a set of Pinned Notes`, `a set of Banned Users` |
| a choice that is also an input or output in signatures | a classification | `a Direction is Up or Down` |

Votes, for example:

```text
a set of Votes with
  an Item
  a Voter
  a Direction is Up or Down
```

This gives `Up Votes` and `Down Votes`, and `direction: Direction` in
signatures. Whether the concept then has one `vote (item, voter, direction:
Direction)` action or separate `upvote` and `downvote` actions is a design
choice about behavior. The state reads the same either way.

### Spelling

```text
a Status is Open, Resolved, or Archived
```

It reuses `is … or`. The alternatives considered were:

| Spelling | Why not |
| --- | --- |
| `a Status: Open, Resolved, or Archived` | the only punctuation in SSF besides commas |
| `a Status of Open, Resolved, or Archived` | reads oddly ("a status of open") |
| `a Status (Open, Resolved, or Archived)` | suggests the values are a side note |

Reasons for `is`:

- **It is the same "is" as containment.** At the top level, `a Trusted User is
  Verified` says each trusted user is in Verified. Inside a block, `a Status is
  Open, Resolved, or Archived` says each note's status is one of those. In
  both, "is" means "is in one of these subsets".
- **It reads aloud:** "a note has a status, which is open, resolved, or
  archived".
- **It combines with the existing field forms:**

  ```text
  a Status is Open or Closed                  ← field "status", type Status
  a workflow Status is Open or Closed         ← field "workflow", type Status
  an optional Outcome is Upheld or Dismissed  ← see "at most one" below
  ```

Details:

- **Values are single capitalized words,** like qualifiers: `InReview`, not
  `In Review`, because two capitalized words already make a subset.
- **Long lists wrap:**

  ```text
  a Stage is
    Draft, Submitted, InReview, Returned, or Accepted
  ```

- **It does not change the user's words.** An earlier proposal named groups
  with an apostrophe, `a Note's Status is …`. It was rejected because it
  applies English grammar to the user's identifier, which many languages do not
  use (see [Names](03-names.md)).

### Naming rules

These follow from rules the notes already have.

**Same name, same type, inside a concept.** If two sets use the same
classification name, it is the same type, with the same values:

```text
a set of Posts with
  a Visibility is Shown or Hidden
a set of Comments with
  a Visibility is Shown or Hidden     ← the same type Visibility: fine
```

If the values differ, the names must differ:

```text
a set of Assignments with
  a Status is Draft, Published, or Archived
a set of Submissions with
  a Status is Pending or Graded       ✗ "Status" already has different values
  a Progress is Pending or Graded     ✓
```

**A value's name is not a type.** `Draft` is a value of `Status`; it cannot
also be used as a value type in the same concept (`submit (Draft)` is an
error). See [Value types](02-value-types.md).

**Values must name distinct subsets.** Two classifications on one set cannot
share a value, because both would name the same subset:

```text
a set of Notes with
  a Status is Open or Closed
  a Thread is Open or Locked          ✗ both would define "Open Notes"
```

**On a parameter's set, a classification follows the same rule as any
field.** It applies to every member the concept mentions:

```text
concept Moderating [User]

a set of Users with
  a Standing is Good, Warned, or Banned
```

Every User this concept mentions, including a report's author, must then have
a standing. If that is not intended, use `optional` (next) or a plain subset.

### At most one: `optional`

```text
a set of Reports with
  a Reporter
  an optional Outcome is Upheld or Dismissed
```

A report may have no outcome yet. When it has one, it has exactly one. This is
the existing meaning of `optional`; nothing new is added.

Commons' Insisting becomes simpler. Today it has three unconnected subsets and
prose about "unsettled" insistences:

```text
a set of Insistences with …
a set of Settled Insistences
a set of Satisfied Insistences
a set of Exhausted Insistences
Rule: at most one unsettled insistence exists per aim …
```

With an optional classification:

```text
a set of Insistences with
  an Aim
  an optional Settlement is Satisfied or Exhausted
```

- An unsettled insistence has no settlement.
- A settled one is satisfied or exhausted, never both.
- "Settled" means "has a settlement", so `Settled Insistences` is not needed.

**When to name the waiting state instead.** Both forms are valid; they mean
different things:

| Use `optional` when | Name the waiting stage when |
| --- | --- |
| "nothing yet" really is absence | the waiting state has its own fields or rules |
| nothing refers to the waiting members as a group | conditions or fields refer to it (`a Pending Report`) |

```text
an optional Outcome is Upheld or Dismissed     ← no outcome yet
a Stage is Open, Upheld, or Dismissed          ← "Open" is a real stage with its own subset
```

Commons' Flagging already names its waiting stage (Open Reports), so it uses
the second form.

### Classifications inside a stage

A stage can have its own classification, declared on the stage's subset:

```text
a set of Grades with
  a Score
  a Stage is Draft, Released, or Excused

a set of Released Grades with
  a releasedOn Time
  a Timeliness is Late or Punctual

a set of Excused Grades with
  a Reason
```

Only released grades have a timeliness, just as only released grades have a
`releasedOn`. Every name is still two words.

**A stage inside a stage has the fields of both.** `Late Grades` and
`Punctual Grades` are subsets of Grades, and every late grade is a released
grade (only released grades have a timeliness). So a `Late Grades` block sees
the fields of Grades, of Released Grades, and its own:

```text
a set of Late Grades with
  a penalty Number
  unique releasedOn          -- fine: releasedOn is a field of every late grade
```

Declaring `a releasedOn Time` again under `Late Grades` is an error: it is
already a field of Released Grades. The same holds for a classification on a
plain subset (`a Severity is Minor or Major` under `a set of Flagged Items
with` gives `Major Items`, which sees Flagged Items' fields), and it chains: a
classification declared inside `Late Grades` would give stages that see all
three blocks' fields. The schema records which subset each such stage lies
inside (`Late` lies inside `Released`), so the engine knows that a grade
leaving Released also leaves Late.

### Leaving a stage: its fields go with it

```text
a set of Notes with
  a Status is Open, Resolved, or Archived
a set of Resolved Notes with
  a resolvedAt Time
```

| Step | Action | Result |
| --- | --- | --- |
| 1 | resolve n1 at 10:00 | Resolved, resolvedAt 10:00 |
| 2 | reopen n1 (status becomes Open) | Open; resolvedAt is gone |
| 3 | resolve n1 again at 14:00 | Resolved, resolvedAt 14:00 |

**Entering a stage requires its fields:**

```text
resolve n1 without a resolvedAt   ✗ "n1 is Resolved but has no resolvedAt"
```

The alternative was that the action must clear the old stage's fields itself,
with a commit failure if it forgets ("n1 is not Resolved but still has a
resolvedAt"). It was rejected:

- **"No automatic cleanup" is not about this.** That principle stops the engine
  from deleting *other* things to keep a promise, such as votes pointing at a
  deleted item. A stage's fields are part of the member's own membership, the
  way a recipe's fields go away when the recipe is deleted. Leaving the stage
  *is* what the author wrote.
- **Every transition out of a stage would repeat bookkeeping.** Reopening,
  archiving, and unpublishing would each have to clear the right fields.
- **A value that should survive leaving the stage does not belong to the
  stage.** "When was this last resolved?", even after reopening, is a fact
  about the note:

  ```text
  a set of Notes with
    a Status is Open, Resolved, or Archived
    an optional lastResolvedAt Time
  ```

Nested classifications follow the same rule: a grade that leaves Released also
loses its timeliness.

**References from elsewhere still protect you.** If a Followup holds `a
Resolved Note`, reopening that note breaks the reference ([promises](12-promises.md), Promise 3) and fails at commit. The engine does not clean the followup up; the
reopening action must deal with it, or refuse.

### Exactly one of two fields

A classification with fields on each stage expresses "exactly one of these
fields". Commons' stress test had this only as prose:

```text
a set of Grants with
  an optional User
  an optional Group
Rule: each Grant has exactly one of user or group
```

Now it is structural:

```text
a set of Grants with
  a Kind is Personal or Shared
a set of Personal Grants with
  a User
a set of Shared Grants with
  a Group
```

A personal grant always has a user, and a shared grant always has a group.
Nothing is `optional`, and nothing is left to prose.

### Engine side

- **Storage.** A classification is one column on the set's rows. Its subsets
  are an index on that column, so "all resolved notes" is a direct lookup.
- **Stage fields** live in a row for that stage, keyed by the member. Changing
  the stage writes the column and removes the old stage's row. A member can
  never be in two stages, even briefly inside a flow.
- **Promises.** A missing classification value, or a stage entered without its
  required fields, is the ordinary "required fields are present" promise
  ([promises](12-promises.md), Promise 2).
- **Generated Rust.** Each classification becomes a Rust enum, such as
  `noting::Status`. The method that moves a member into a stage requires that
  stage's fields, so a missing field is a compile error:

  ```rust
  tx.notes().set_resolved(n1, ResolvedFields { resolved_at: now });
  tx.notes().set_open(n1);          // the Resolved fields go with the stage
  ```

- **The wire.** Values are lowercase strings, such as `"resolved"`. The casing
  of multi-word values (`"inreview"` or `"in_review"`) is still to decide.
  Inputs are checked at the HTTP boundary, before a flow starts.

## Classifications in signatures

A signature refers to a classification by its type name, like any field type:

```text
concept Noting [Learner]

a set of Notes with
  a Learner
  a Body
  a Status is Open, Resolved, or Archived
  a Visibility is Shown or Hidden
a set of Resolved Notes with
  a resolvedAt Time

write (Learner, Body) : (Note)
resolve (Note)
setVisibility (Note, to: Visibility)

notes (Learner) : many (Note, Body, Status, Visibility)
```

A client receives:

```json
{ "note": "n1", "body": "…", "status": "resolved", "visibility": "shown" }
```

- **Reporting** a member's stage is just an output of its classification type.
  This covers most of commons' `status: String` outputs.
- **Choosing** is an input of that type. It accepts every value of the type.
  To rule a value out, add a refusal, such as `refuses AlreadyOpen when to is
  Open`.
- **This does not contradict "subsets are not types in signatures"** (see [Sets, subsets, and containment](04-subsets.md)).
  `"resolved"` is a value naming a stage, not a member with a hidden membership
  check, and it brings in no subtypes.

### Recommended guidance for other choices (not yet confirmed)

This came out of the advisory round. The guidance is recommended, but it has
not been explicitly confirmed:

| The choice | Model it as | Example |
| --- | --- | --- |
| needs different inputs, or does different things | separate actions | `release (grade, releasedOn)` and `excuse (grade, reason)`; `createCompetencyItem` and `createPointItem` |
| is among things that can be listed, added, or renamed | a set, with an identity as the input | `a set of Roles with a Name`; `assign (user, role: Role)` |
| is outside data, or not stored at all | an opaque value type, whose Rust type decides what is valid; if it is a Rust enum, its options can be published to clients | `a Currency`; `_feed (order: Order)` |
| is a member's stage, and the action does the same thing for each choice | a classification input | `setVisibility (note, to: Visibility)` |

**Proposed warning.** The checker warns when a classification input can choose
a stage with a required field for which the action takes no input. For example,
`move (grade, to: Stage)` can choose Excused, which needs a `Reason`. The
warning points the author towards separate actions.

## How this was reached

1. **Subsets replaced enumerations,** as the team intended. That lost "one at a
   time".
2. **A group sentence restored it:** `a Grade is Draft, Released, or Excused`,
   checked at commit. Three advisors (Opus 5.5, GPT-6.2 Astra, Gemini 4 Neon)
   reviewed it with subsets of subsets: `../advisors/01-subsets-and-stages/brief.md`,
   with answers in `../advisors/01-subsets-and-stages/responses.md`. All three agreed on
   one-qualifier names and on stages meaning "exactly one", checked at commit.
3. **Reporting and choosing stages in signatures** went to a second advisory
   round: `../advisors/02-fixed-choices/brief.md`, with answers in
   `../advisors/02-fixed-choices/responses.md`. All three agreed that signatures should carry
   stage values tied to the state, and rejected free-standing choice lists.
   One advisor suggested naming the group; that led to a proposal written
   `a Note's Status is …`.
4. **The lead designer's review** found three problems: a note's status was
   declared outside `a set of Notes with`, so its fields were not all visible
   in one place; the apostrophe applies English grammar to the user's word;
   and writing values out in signatures (`to: Shown or Hidden`) made them look
   like types. Declaring the classification as a field inside the set solves
   all three.
