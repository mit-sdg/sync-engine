# Sets, subsets, and containment

> **Changed 2026-12-09, after the group meeting:** containment sentences (`a Trusted User is Verified`) were removed from SSF. The sections on containment below are kept as history. See [README](README.md).

## An external type has an implicit set

This was agreed earlier by the team and is kept. A parameter `User` gives the
concept an implicit set `Users`: every User the concept's state mentions.

## Plain subsets

Two capitalized words make a subset. A plain subset is an independent mark:
a member is in it or not, and plain subsets may overlap.

```text
a set of Tasks
a set of Flagged Tasks
a set of Archived Tasks      ← a task can be flagged and archived
```

Use a plain subset for a yes/no mark whose "no" side needs no name: Pinned
Notes, Banned Users, Verified Users.

## Subset names: one qualifier and the top-level set

A subset is always named by **one qualifier plus its top-level set** (or a
parameter's implicit set):

```text
a set of Users
a set of Verified Users
a set of Trusted Users              ← fine: one qualifier, top-level parent
a set of Trusted Verified Users     ← not allowed
```

This removes two things from today's SSF:

- **Subsets of subsets named by stacking.** `Trusted Verified Users` used to
  mean a subset of `Verified Users`. English reads stacked adjectives as
  "both", "trusted *and* verified", but SSF made it a separate set with no
  connection to `Trusted Users`:

  | User | Trusted Users | Verified Users | Trusted Verified Users |
  | --- | --- | --- | --- |
  | Ari | yes | yes | no, which SSF allowed |

- **The qualifier naming rule.** It forbade `Trusted Verified Users` whenever
  `Trusted Users` existed, only to block the worst case of that misreading.
  Its author doubted whether it was needed.

A name now says exactly one thing: which top-level set its members belong to,
and what it calls them. Commons' 42 subsets already all have this shape.

Relations between subsets are stated in other ways: classifications (next) and
containment sentences (further below). Neither has a depth limit.

## Containment

A top-level sentence says every member of one subset is also in another:

```text
a set of Users
a set of Verified Users with
  a verifiedOn Time
a set of Trusted Users

a Trusted User is Verified
```

| Step | Action | Result at commit |
| --- | --- | --- |
| 1 | verify Ari | ✓ |
| 2 | trust Ari | ✓ |
| 3 | trust Bo, who is not verified | ✗ Bo is Trusted but not Verified |
| 4 | revoke Ari's verification, but leave Ari trusted | ✗ Ari is Trusted but not Verified |

This is what stacked names (`Trusted Verified Users`) were reaching for, now
stated explicitly and checked. Containment chains to any depth:
`a Core User is Trusted`.

**A sentence constrains only its subject.** `a Trusted User is Verified` does
not say every verified user is trusted. That matches the English. If both
directions are wanted, write both sentences (which the checker then flags,
because the two sets become equal).

### Why containment is kept

Without it, three things would be lost:

1. **"Every trusted user is verified" would not be checked.** Steps 3 and 4
   above would pass silently, and the rule would become a `Rule:` line.
2. **Inherited fields would not be guaranteed.** If trusted users must be
   verified, every trusted user has a `verifiedOn`. Without containment, a
   trusted user could lack one. The workarounds are worse: a second copy of
   `verifiedOn` on Trusted Users, which can disagree with the first, or an
   `optional` field.
3. **A stage could not constrain an independent subset.** For example,
   `a Pinned Note is Open`: only open notes may be pinned.

Commons rarely needs containment today: it has no subsets of subsets, and its
`Rule:` lines contain almost no containment phrasing. It is kept because it is
small, it reads naturally, and banning it would be an arbitrary limit.

Earlier, a group form of this sentence (`a Grade is Draft, Released, or
Excused`) stated stages, and containment was its one-alternative case. The
group form is replaced by classifications. Containment remains as the one
top-level sentence.

**A likely misreading.** `a Trusted User is Verified` can be read as "trusting
a user verifies them". It does not; nothing happens automatically. The commit
error says plainly that the trusting action must also verify the user, or
refuse.

### Warnings

| Written | Why it is suspicious |
| --- | --- |
| `a Grade is Released`, where `Grades` is a top-level set | It forces *every* grade to be released, so the stage is pointless. |
| `a Trusted User is Verified` and `a Verified User is Trusted` | The two sets become equal. |

### Engine side

At commit, for every member that joined or left a subset in the flow, the
engine checks the containment sentences about those subsets ([promises](12-promises.md), Promise 4):

```text
revoke removed Ari from Verified Users, but Ari is still in Trusted Users
  ("a Trusted User is Verified")
```

The cost is a few membership lookups per changed member.

## Subsets are not types in action signatures

An action takes the set's type and refuses when the member is not in the subset:

```text
vouch (sponsor: User, candidate: User)
  refuses UnverifiedSponsor when the sponsor is not a Verified User
```

`vouch (sponsor: Verified User, ...)` is not allowed. This keeps the existing
rule.

- **Membership is state, and it changes over time; a type does not.** A subset
  in a signature looks like a type check, but it could only be checked when the
  action runs. It would be a precondition and a hidden refusal disguised as a
  type. Daniel raised the same problem in the team thread: `reject(user:
  Banned)` "raises the question: is there an implicit when clause".
- **Compositions stay free of subtypes.** Values crossing concepts are matched
  by type equality ([Value types](02-value-types.md)). A "Verified User is also a User" relationship
  would complicate that everywhere.

Subset-typed *fields in State* stay allowed. That is different: it is a fact the
concept maintains, and the engine checks it at commit ([promises](12-promises.md), Promise 3).

## Accidental subsets: a warning

Two capitalized words still make a subset; that is the team's earlier decision
and it stays. The language gains no syntax for this. The checker gains one
warning, for the situation that signals an accident.

Qualifiers are normally adjectives: Verified, Done, Pinned, Pending. An
accident looks different: the qualifier is a word that names **another set or
a parameter** in the same concept.

```text
concept Cooking [Ingredient]

a set of Recipes with
  a set of Recipe Ingredients
```

"Recipe" is both the qualifier of `Recipe Ingredients` and the singular of
`Recipes`:

```text
warning: "Recipe Ingredients" is read as a subset of Ingredients, qualified by "Recipe".
  "Recipe" is also a set in this concept (Recipes).
  If you meant something about each ingredient of a recipe:
    a set of Recipes with
      a set of Ingredients with
        an Amount
  If you meant a new type, write it as one word: RecipeIngredients
```

The same warning applies when the qualifier names a parameter:

```text
concept Cooking [Recipe, Ingredient]

a set of Recipe Ingredients     ← warns: "Recipe" is a parameter of this concept
```

These do **not** warn, because their qualifiers name no set or parameter in
the concept:

```text
a set of Verified Users
a set of Done Tasks
a seq of Pinned Items
```

It is a warning, not an error, in both cases, because the subset reading can be
what the author meant.

**Engine side:** nothing at runtime. For each subset, the specification
checker tests whether its qualifier matches the singular of another set, or a
parameter, in the same concept.

## What this does not cover

- **Transitions**, such as "a released grade never goes back to Draft". These
  are about how state changes, so they stay in action conditions or `Rule:`
  lines.
- **Numeric and temporal rules**, such as "ends after it starts", "bookings of
  one room never overlap", or "a poll has at least two options". These stay
  `Rule:` lines.
