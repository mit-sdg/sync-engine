# Advisory brief 3b: uniqueness, final check

This is a short follow-up to brief 3, in the same conversation. Do not read any
other file, run other commands, or search. This is analysis only: do not edit,
create, or delete any files, and do not write code. Answer directly in your
reply.

The three advisors' answers to brief 3 were combined into the version below.
Where they disagreed (whole-collection uniqueness), the choice made is marked.

## Final version

1. **Two forms.** The field form is `a unique Email`, and the line form is
   `unique item and voter`. Longer lines use the same list rule as
   classifications: `unique person, target, and kind`. The final comma is
   optional, and a formatter prints the Oxford comma. Field order does not
   matter. Modifiers have one fixed order: `an optional unique Email`.
2. **Uniqueness within a stage.** `unique` on a subset constrains only that
   subset's members. A classification value is a subset, so `a set of Applied
   Uses with unique learner and item` means at most one applied use per
   learner and item. Moving a member into the stage is checked too, and the
   error names the move: "reinstate moved u1 to Applied, but u2 already has
   (Ari, HW3)". There is no `among` keyword. When the scope is "members with no
   outcome yet", the waiting stage is named (`Unsettled Insistences`).
3. **Equality is the value type's stored form.** A type that should ignore
   spaces or case normalizes when a value is created. The engine never calls a
   custom equality. "Unique ignoring case, shown as typed" is two fields:
   `a Username` and `a unique UsernameKey`. A value whose normalization is part
   of its meaning gets its own type (`PolicyName`).
4. **Per owner** inside a set field's `with` block.
5. **Promise 5, checked at commit.**
   - A swap within one flow commits.
   - Between concurrent flows, the index decides; the loser gets the
     uniqueness error, which names the declaration and both members.
   - During a flow, a lookup that expects at most one row but finds two is a
     fault naming the constraint.
   - Every unique key gets a generated lookup (`find_by_email`), so actions
     can refuse with a domain error. The promise is the backstop.
6. **Absent values do not collide.** A member is constrained only when it has
   every value the line names. The checker adds a note when a line names an
   optional field. If absence should count, it becomes a named stage with
   `unique` on it.
7. **No uniqueness over whole collections.** *(Two advisors advised keeping
   it, one advised dropping it. It is dropped.)* `a unique members set of
   Learner` is an error, because it has three readings. The error points to:
   - `a set of Learners with an optional Team`, for "no learner in two teams";
   - a `Rule:` line, for "one conversation per group of participants".

   It can be added back later with one precise meaning, if a second real use
   appears.
8. **`unique` on a classification** has its plain meaning: `an optional
   unique Medal is Gold, Silver, or Bronze`.
9. **`unique` on a singleton's own field** is an error.

**A running application:** adding a constraint, or changing a type's
normalization, makes the engine re-check uniqueness at startup. Existing
duplicates stop startup with a message naming them, and fixing them is a
migration.

**Engine:** one unique index per constraint, partial for a constraint on a
stage. A unique key with every part present gives the planner an access path
that returns at most one row.

**Not covered:** a list with no repeats. One advisor proposed making every
`seq` an ordered set; that goes to the next item, collections of values.

## What to send back

One of: **accept**, **accept with a change** (say which), or **reject** (say
why). Then name any remaining concern you consider serious. Keep it under 200
words.
