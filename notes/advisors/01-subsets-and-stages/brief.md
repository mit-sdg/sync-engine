# Advisory brief: subsets of subsets, and stages

You are advising on the design of a small notation. Read this whole brief, then
answer directly in your reply.

Everything you need is in this brief. Do not read any other file, run
commands, or search. This is analysis only: do not edit, create, or delete any
files, and do not write code.

---

## Background

### Concept design

Concept design structures software as independent **concepts**. Each is a
self-contained unit of state and behavior with one purpose, such as
Authenticating, Commenting, Voting, or Grading. A concept never refers to
another concept's state. Concepts are composed by **reactions**: rules that
respond to one concept's actions by invoking actions of others.

Each concept has a specification with a purpose, a principle (a short
scenario), state, actions, and queries. A new engine, written in Rust, is being
built to execute these specifications directly. The engine owns each concept's
state, and it checks the state's structural promises whenever a transaction
commits.

### Simple State Form (SSF)

SSF is the notation for a concept's state. It is English-like and relational.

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

- **Parameters.** `concept Vouching [User]` makes `User` a type parameter,
  supplied by the application. A parameter has an implicit set: every User the
  concept's state mentions.
- **Sets.** `a set of Users with …` declares a set and its fields. Each field
  is a relation. The member type is the plural minus "s" (`Users` → `User`).
  Any other plural is written explicitly: `a set of People (Person)`.
- **Fields.** `a Reputation` is a field named `reputation` of type
  `Reputation`; the name comes from the type. `a sponsor User` is a field named
  `sponsor` of type `User`. Lowercase words are field names; capitalized words
  are types or sets.
- **Value types.** A capitalized name that is neither a set nor a parameter is
  an opaque value type, such as `Reputation` or `Time`. The implementation
  chooses its representation. There are no built-in primitives.
- **Subsets.** Two or more capitalized words make a subset. `a set of Verified
  Users` is a subset of `Users`, with the qualifier "Verified". Subsets may
  overlap; they are not disjoint by default. Fields declared on a subset apply
  only to its members.
- **Modifiers.** `optional` marks a field that may be absent. `unique` marks
  uniqueness.
- **Rules.** A `Rule:` line holds a prose invariant. Nothing checks it.
- **Order.** `seq` instead of `set` means the members are in an order that
  actions control. A subset may be a seq.
- **Fields on a set field.** A set field may have its own fields:

  ```text
  a set of Recipes with
    a set of Ingredients with
      an Amount
  ```

  This means one amount per (recipe, ingredient) pair.

### Promises the engine checks at commit

1. **A plain set holds everything of its type.** A plain set is a top-level,
   unqualified one. Every member of its type that the state mentions anywhere
   must be in the set, with the set's fields.
2. **Required fields are present.** A field not marked `optional` must have a
   value.
3. **A subset-typed field holds only members of that subset, at every
   moment.** For example, `a sponsor Verified User`.

A violation rolls the transaction back, with an error that names the
declaration. The engine never cleans up automatically to keep a promise; the
action must do it, or refuse.

### Decisions already made (not open for discussion)

- **Enumerations are removed.** Classifications are expressed with subsets.

  Before:

  ```text
  Status is OPEN or DONE

  a set of Tasks with
    a Status

  a set of Completed Tasks where status is DONE
  ```

  After:

  ```text
  a set of Tasks
  a set of Done Tasks
  ```

  Subset conditions such as `where status is DONE` are gone.

- **Action signatures use set types, never subsets.** Membership is stated as a
  precondition: `vouch (sponsor: User, …) where sponsor is in Verified Users`.
- **`Rule:` lines stay prose.** The team decided not to add a separate formal
  keyword for checkable rules, judging that it would not add enough value.
- **Aliases are removed.** Each type has exactly one name.
- **The lead designer's guiding principle:** keep the language minimal, with a
  few simple primitives, while making it very pleasant to use. Prefer extending
  an existing form over adding a keyword. Fixed limits such as "only one level
  deep" feel arbitrary.

### Team history relevant to these questions

- **Nesting.** One senior team member proposed nesting subsets: `a rejected
  set of banned Users` introduced Rejected as a subset of Banned. Today this is
  spelled `a set of Rejected Banned Users`.
- **The qualifier rule.** Another team member proposed a naming rule. A
  qualifier may be reused on different top-level sets, such as Pending
  Invitations and Pending Users, but not twice in one subset hierarchy. Given
  `Trusted Users` and `Verified Users`, the subset `Trusted Verified Users` is
  rejected, "because it would look related to Trusted Users without being its
  subset, and worse suggest some sort of dynamic AND operation". The same
  person added that "this part of the rule might need a bit more thinking or
  examples to see if it pans out, or is even necessary".
- **Kind hierarchies.** The same person wrote that subsets classifying by
  kind, with noun qualifiers such as `Directory Nodes`, are rarer, and that
  "kind hierarchies are maybe a conceptual smell that gets you into OOP
  inheritance land".
- **`optional` as a smell.** They also called `optional` a smell, preferring a
  subset that carries required fields (`Verified Users with a verifiedOn`)
  over an optional field on all users.
- **Subsets for enumerations.** The team intended subsets to replace
  enumerations. A stress test of the notation listed, among things only
  expressible as `Rule:` lines: "each Grant has exactly one of user or group".

### Data from the largest real application (55 concept specifications)

- There are **42 subset declarations**. **None** is a subset of another subset,
  and no field is typed by a subset.
- There are **270 `Rule:` lines**. About 54 of them mention either/or,
  both/neither, or one field's presence depending on another's.
- **Most subsets are lifecycle stages**, groups where each member should be in
  exactly one:
  - Draft / Published / Archived Assignments
  - Draft / Released / Excused Grades
  - Open / Upheld / Dismissed Reports
  - Open / Resolved / Archived Notes
  - Settled / Satisfied / Exhausted Insistences
  - Applied / Canceled Uses
  - Active / Archived GradeItems

---

## Question A: subsets of subsets, and the qualifier naming rule

Today a subset may have its own subsets:

```text
a set of Users
a set of Verified Users
a set of Trusted Verified Users      ← a subset of Verified Users
```

Together with the naming rule, which forbids `Trusted Verified Users` when
`Trusted Users` also exists. The rule exists because English reads stacked
adjectives as "both", while SSF would make `Trusted Verified Users` a separate
set, unrelated to `Trusted Users`:

| User | Trusted Users | Verified Users | Trusted Verified Users |
| --- | --- | --- | --- |
| Ari | yes | yes | no, which SSF would allow |

**Options:**

1. **Keep today's rules:** nesting allowed, plus the qualifier naming rule.
2. **No subsets of subsets.** A subset's parent is always a top-level set, or a
   parameter's implicit set, so every subset name is exactly "Qualifier
   Parent". The naming rule disappears. "Every trusted user is verified" can no
   longer be stated structurally; it becomes a `Rule:` line, which nothing
   checks.
3. **Stacked qualifiers mean intersection.** `Trusted Verified Users` would be
   the members of both `Trusted Users` and `Verified Users`. That makes it a
   computed set, not stored state, so actions cannot add members to it
   directly.
4. **Anything else** you think is better.

---

## Question B: stages, where each member is in exactly one subset of a group

With enumerations gone, nothing says a grade cannot be in both `Draft Grades`
and `Released Grades`:

```text
a set of Grades with
  a Score
a set of Draft Grades
a set of Released Grades
a set of Excused Grades
```

| Step | Action | Draft Grades | Released Grades |
| --- | --- | --- | --- |
| 1 | draft g1 | g1 | |
| 2 | release g1, but forget to remove it from Draft | g1 | g1 |

Nothing objects.

There are two different constraints to consider:

- **exclusive:** a member is in at most one subset of the group;
- **exactly one:** exclusive, and every member is in one of them. For a newly
  created member, this means the creating action must place it in a stage.

**Options:**

1. **A `Rule:` line only.** It is prose, and nothing checks it.
2. **A structural statement** that a group of subsets are alternatives,
   possibly reusing SSF's existing word `or`. One possible spelling, which is
   only an illustration:

   ```text
   a Grade is Draft, Released, or Excused
   ```

   The engine would check it at commit; intermediate states inside a
   transaction are fine. It could also store the stage as a single column, so
   moving a grade between stages is one write.
3. **Anything else**, such as a different declaration form, or a different
   way to model stages altogether.

**Interplay with Question A.** Does a stage group need subsets of its own (for
example, Late Released Grades)? Is the existence of stages a reason to keep
nesting, or to drop it?

---

## What to send back

For **each** question:

1. Your recommendation, with reasoning.
2. Risks and failure cases of your recommendation. Be concrete: show a small
   specification where it goes wrong, or reads badly.
3. What you would reject, and why.
4. Any option this brief missed.

Keep the whole answer under about 1,000 words. Use notation examples where they
help. Reply in your response; do not write files.
