# Uniqueness

`unique` says that no two members of a declaration share a value, or a
combination of values. The engine checks it at every commit ([promises](12-promises.md), Promise 5).

```text
concept Authenticating

a set of Accounts with
  a unique Email                     ← no two accounts share an email
  a PasswordHash
```

| Step | Action | Result |
| --- | --- | --- |
| 1 | register Ari with ari@mit.edu | ✓ |
| 2 | register Bo with bo@mit.edu | ✓ |
| 3 | register Cy with ari@mit.edu | ✗ the email is already used by Ari's account |

## Two forms

**The field form** is for one field (`a unique Email`). **The line form** is
for a combination:

```text
concept Voting [Voter, Item]

a set of Votes with
  an Item
  a Voter
  unique item and voter              ← one vote per voter per item
```

Many votes can share an item, and many can share a voter, but no two can share
both.

**Longer combinations are lists,** with the same list rule as
classifications:

```text
concept Reacting [Person, Target]

a set of Reactions with
  a Person
  a Target
  a Kind is Like, Laugh, or Wow
  unique person, target, and kind    ← one "like" per person per post, one "laugh", one "wow"
```

- The final comma is optional (`unique person, target and kind`); a formatter
  prints the Oxford comma.
- Field order does not matter.
- Modifiers have one fixed order: `an optional unique Email`.

## Uniqueness within a stage

Put `unique` on the stage. A classification value is a subset, and `unique` on
a subset constrains only that subset's members:

```text
concept Banking [Learner, Item]

a set of Uses with
  a Learner
  an Item
  a Days
  a Status is Applied or Canceled

a set of Applied Uses with
  unique learner and item            ← at most one applied use per learner and item
```

| Step | Action | Result |
| --- | --- | --- |
| 1 | Ari applies 2 days to HW3 (u1, Applied) | ✓ |
| 2 | Ari cancels u1 (u1, Canceled) | ✓ |
| 3 | Ari applies 1 day to HW3 (u2, Applied) | ✓ canceled uses don't count |
| 4 | Ari applies again to HW3 (u3, Applied) | ✗ u2 is already applied for (Ari, HW3) |
| 5 | reinstate u1 (back to Applied) | ✗ same reason: moving into the stage is checked too |

```text
reinstate moved u1 to Applied, but u2 already has (Ari, HW3)
  (Applied Uses: "unique learner and item")
```

More examples with the same shape:

```text
a set of Editions with
  a Material
  a Status is Open or Closed
a set of Open Editions with
  unique material                    ← closed editions pile up; only one is open

a set of Insistences with
  an Aim
  a Stage is Unsettled, Satisfied, or Exhausted
a set of Unsettled Insistences with
  unique aim                         ← the waiting stage is named so the rule has a place
```

There is no `among` keyword: a stage's block is where facts about that stage
already live.

## What "equal" means

SSF does not define equality; the value type does. The engine's index and
commit check compare keys with the value type's own `Eq` and `Hash`, which must
agree (updated 2026-12-10 to match the engine; an earlier version of this note
said the stored form was compared). A type can get its equality by normalizing
when a value is created, or by comparing in a way that ignores what doesn't
matter. Changing a type's equality changes what is stored as unique, so it
bumps the type's normalization version, which a start checks.

```text
a set of Policies with
  a unique PolicyName
```

```rust
pub struct PolicyName(String);                 // always stored trimmed and lowercased
impl PolicyName {
    pub fn new(s: &str) -> Self { PolicyName(s.trim().to_lowercase()) }
}
```

| Step | Action | Stored name | Result |
| --- | --- | --- | --- |
| 1 | create "Final Grades" | `final grades` | ✓ |
| 2 | create "  final grades " | `final grades` | ✗ already used |

"Unique ignoring case, but shown as typed" is one value type whose equality
ignores case while it keeps the text as typed:

```text
a set of Accounts with
  a unique Username                  ← shown as "AriN"; equal to "arin"
```

A separate `UsernameKey` field kept in step by the actions would work too, but
a rename that forgets the key leaves the index protecting a stale value, and
nothing checks that the two agree.

Give a value its own type (`PolicyName`) when normalization is part of its
meaning, rather than putting the rule in a general-purpose `Name`.

## Per owner, inside a set field's block

```text
a set of Recipes with
  a set of Ingredients with
    an Amount
    a Step
    unique step                      ← no two ingredients of one recipe share a step
```

Bread and Cake can both have an ingredient at step 1; Bread cannot have two.

## Absent values do not collide

A member is constrained only when it has **every** value the line names.

```text
a set of Accounts with
  an optional unique Phone           ← many accounts can have no phone
```

In a combination this can surprise:

```text
a set of Registrations with
  a Learner
  a Course
  an optional Section
  unique learner, course, and section
```

| Learner | Course | Section | Allowed? |
| --- | --- | --- | --- |
| Ari | 6.101 | 1 | ✓ |
| Ari | 6.101 | 2 | ✓ different section |
| Ari | 6.101 | (none) | ✓ |
| Ari | 6.101 | (none) | ✓ **also allowed** |

The checker adds a note when a line names an optional field. If "no section"
should count as a value, make it a stage and put `unique` on that stage.

## No uniqueness over whole collections

Today `unique` can be put on a collection field:

```text
a set of Teams with
  a unique members set of Learner
```

That is now an error, because it reads three ways:

| Reading | Meaning |
| --- | --- |
| today's meaning | no two teams have exactly the same members |
| the more common need | no learner is in two teams |
| another plausible reading | no learner is listed twice in one team |

The error points to the right form for each need. For "no learner is in two
teams", either declare the team on the learner's side, or make membership its
own set:

```text
a set of Learners with
  an optional Team                   ← one team per learner

a set of Memberships with
  a Team
  a unique Learner                   ← each learner appears in at most one membership
```

Both work whether `Learner` is a parameter or the concept's own set. For "one
conversation per group of participants", use a `Rule:` line:

```text
a set of Conversations with
  a set of Participants
  Rule: no two conversations have the same participants
```

Whole-collection uniqueness can be added back with one precise meaning if a second real use appears.
Adding it later breaks nothing; removing it later would.

## On a classification

```text
a set of Entries with
  an Athlete
  an optional unique Medal is Gold, Silver, or Bronze
```

At most one gold, one silver, and one bronze; everyone else has no medal.

## On a singleton

A singleton has one member, so there is nothing to compare. `unique` on a
singleton's **own** field is an error. Inside a set field's block within a
singleton, `unique` is per owner as usual and stays allowed:

```text
a Blocklist with
  a set of Entries with
    a Word
    unique word                      ← allowed: no two entries share a word
```

## Changing an application that is already running

| Change | What happens at startup |
| --- | --- |
| add `unique Email` to existing data | the engine builds the new index; existing duplicates stop startup with a message naming them; fixing them is a migration |
| change `PolicyName` to also lowercase | see below |

**A change to a type's normalization lives in Rust, so the engine cannot see
it directly.** Without care, stored values keep the old form, new values get
the new one, and `"Ann "` (stored) and `"Ann"` (new) both pass the index:
uniqueness would break silently. The rule that prevents this: **a value
type's decoding produces its normalized form.** The engine loads every stored
value through that decoding when it starts, and rebuilds its indexes in memory
anyway, so stored values are re-normalized on load and any new collisions stop
startup with a message naming them.

## Engine side

- **Indexes:** one unique index per constraint, covering only the constraint's
  scope (a stage, a plain subset, or one owner's set field). The engine
  maintains its own indexes and sees every write, so a constraint on a plain
  subset, whose members and key fields may be stored apart, is indexed the
  same way. How subset membership is laid out (a column on the parent row, or
  a separate table) is an engine choice.
- **Checking:** at commit, for rows the flow inserted or changed, including
  members moving into a stage. A swap within one flow commits.
- **Concurrent flows:** the index decides; the flow that loses gets the
  uniqueness error, naming the declaration and both members.
- **During a flow:** a lookup that expects at most one row but finds two
  (possible only in the middle of a swap) is a fault naming the constraint. The
  lookup's documentation says so: look up before swapping.
- **Generated lookups:** every unique key gets one, so actions can refuse with
  a clear domain error and the promise is only the backstop:

  ```rust
  if tx.accounts().find_by_email(&i.email).is_some() {
      return Err(refuse!(EMAIL_TAKEN));
  }
  tx.uses().find_applied_by_learner_and_item(&ari, &hw3)   // Option<UseId>
  ```

- **Scope is part of every lookup.** `find_applied_by_learner_and_item`
  returns at most one use among Applied Uses; the same pair across all Uses can
  match several canceled ones. A lookup by step names its recipe. The planner's
  "at most one row" guarantee likewise holds only within the scope, and only
  when every part of the key is present.

## How this was decided

Brief `../advisors/05-uniqueness/1-brief.md`: all three advisors (Opus 5.5, GPT-6.2
Astra, Fable 5.2) accepted points 1–6 and 8, and added the stored-form
equality rule, commit-time checking for swaps, generated lookups, the
optional-field note, and startup re-checks. On whole-collection uniqueness,
Opus and Astra advised keeping it; Fable advised dropping it because of its
three readings. It was dropped, since adding it back later breaks nothing.
The final wording went to the advisors as `../advisors/05-uniqueness/2-final-brief.md`. All
three accepted with small changes: Opus 5.5 limited the singleton rule to a
singleton's own fields and asked to document mid-swap lookups; Fable 5.2 added
the membership form to the collection error and caught that normalization
changes are invisible to the engine, which led to the decoding rule; GPT-6.2
Astra made scope part of every lookup and flagged that a display name and its
key can drift apart.
