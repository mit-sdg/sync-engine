# Advisory brief 3: uniqueness

This is the next question in the same conversation. The background from brief
1 still applies, and so do the decisions on singletons and singleton subsets.
Do not read any other file, run other commands, or search. This is analysis
only: do not edit, create, or delete any files, and do not write code. Answer
directly in your reply.

---

## Today's notation

```text
a set of Accounts with
  a unique Email                     ← no two accounts share an email

a set of Votes with
  an Item
  a Voter
  unique item and voter              ← no two votes share both
```

Today's rules:

- **Field modifier and line.** `unique` as a field modifier is shorthand for a
  line naming that one field. A line names a combination: `unique item and
  voter` means no two members share both, though many can share either one.
  Field order in a line does not matter.
- **On a subset,** `unique` constrains only that subset's members, and may name
  fields inherited from the parent.
- **`optional unique`:** members without the value do not collide. Values that
  are present remain unique.
- **A unique collection field** compares the whole collection. `a unique
  participants set of Person` means no two conversations have exactly the same
  participants.

## Things that have changed since

- **Classifications.** `a Status is Applied or Canceled` makes `Applied Uses`
  and `Canceled Uses` real subsets, and `a set of Applied Uses with …` adds
  declarations to that stage.
- **Fields on a set field.** Inside `a set of Recipes with` / `a set of
  Ingredients with …`, `unique` has already been decided to mean unique within
  one owner (one recipe).
- **Value types are opaque.** The Rust implementation defines each value
  type's representation, and with it what "equal" means.
- **Promises are checked at commit.** Uniqueness is not yet listed among them.

## What applications need

A survey of a real application (built in a hurry, so treat it as evidence of
needs, not good design) found no formal `unique` at all. It had about 30 prose
`Rule:` lines saying "at most one":

| Prose rule | Shape |
| --- | --- |
| "an address identifies at most one user" | one field |
| "at most one attendance exists per gathering and attendee" | a pair |
| "a person has at most one reaction of a given kind on a target" | a triple |
| "a learner has at most one applied use per item" | a pair, among one stage only |
| "at most one unsettled insistence exists per aim" | one field, among members with no outcome yet |
| "at most one open edition exists for a material at a time" | one field, among one stage only |
| "policy names are unique after trimming" | one field, with normalized equality |

## Proposal to critique

1. **Keep both forms.** Write longer lines as lists in the same style as
   classifications: `unique person, kind, and target`. Today's grammar requires
   `unique person and kind and target`.
2. **Uniqueness within a stage** uses the existing rule that `unique` on a
   subset constrains only that subset:

   ```text
   a set of Uses with
     a Learner
     an Item
     a Status is Applied or Canceled

   a set of Applied Uses with
     unique learner and item          ← at most one applied use per learner and item
   ```

   Canceled uses may repeat. When the scope is "members with no value yet",
   the author names that stage, following existing guidance:

   ```text
   a set of Insistences with
     an Aim
     a Stage is Unsettled, Satisfied, or Exhausted
   a set of Unsettled Insistences with
     unique aim
   ```

3. **Equality comes from the value type.** "Unique after trimming" or "unique
   ignoring case" is not written in SSF. The Rust type for `Name` defines
   equality, for example by trimming when the value is built. The alternative
   would be SSF syntax such as `unique ignoring case`.
4. **Inside a set field's `with` block, `unique` is per owner** (already
   decided).
5. **Uniqueness becomes a promise** (Promise 5), checked at commit like the
   others:

   ```text
   apply added Use u7 for (Ari, HW3), but Applied Use u2 already has it
     (Applied Uses: "unique learner and item")
   ```

6. **Absent values never collide.** This applies to a single optional field and
   to any combination that includes an absent optional field.
7. **Whole-collection uniqueness stays.** For example, a direct-message concept
   says no two conversations have the same participants. The alternative is to
   drop it to make the language smaller, leaving it to a `Rule:` line.
8. **`unique` on a classification field is allowed,** with its plain meaning.
   For example, `a unique Medal is Gold, Silver, or Bronze` means at most one
   gold, one silver, and one bronze.

Engine side: one unique index per constraint, with a partial index for a
constraint on a stage. The planner uses unique constraints as access paths,
since a lookup on them returns at most one row.

Things to consider:

- Is placing a stage's uniqueness on the stage's subset declaration clear to
  readers, or should it be written next to the set's own fields (for example
  `unique learner and item among Applied Uses`)?
- How uniqueness interacts with stage changes. Moving u2 back to Applied while
  another applied use exists for the same pair should fail at commit.
- Whether lists without the final comma (`unique a, b and c`) are also
  accepted.
- How a list with no repeats should be stated, for example a quiz's ordered
  questions. Today a field `seq` may repeat values, and an action refuses
  duplicates.

---

## What to send back

1. Your recommendation on each numbered point (accept, change, or reject),
   with reasoning.
2. Risks and failure cases. Be concrete.
3. Any option this brief missed.

Keep the answer under about 600 words. Reply in your response; do not write
files.
