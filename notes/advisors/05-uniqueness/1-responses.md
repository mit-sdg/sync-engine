# Advisor responses: uniqueness

Responses to `ssf-03-unique.md`, saved verbatim from each advisor's final reply.

---

## Opus 5.5

**1. Recommendations by point**

1. **Keep both forms; lists like classifications: accept.** Also accept `unique a, b and c` without the final comma. Rejecting a comma would be an arbitrary limit. A formatter can make the style consistent.
2. **Stage uniqueness on the stage's subset: accept.** The subset block is already where a stage's facts live, so nothing new is needed. Reject `among Applied Uses`: it adds a keyword to say what placement already says. The risk is that someone reading only `Uses` misses the rule. Generated docs and error messages solve that, as the error in point 5 already shows. The same placement works for plain subsets, and stage-only fields like `resolvedAt` can be named too.
3. **Equality from the value type: accept, with one condition.** Equality must be equality of the stored form, so types normalize when the value is built. The engine must not call a custom `Eq`. If `Name`'s `Eq` trims but `Name("Bob ")` is stored untrimmed, the database index sees two different values and the promise silently fails. When "keep the original spelling, unique ignoring case" is needed, the author declares two fields: `a Name` and `a unique NameKey`. That is explicit and needs no new syntax.
4. **Per owner inside a set field's `with` block: accept** (already decided).
5. **Promise 5: accept, checked at commit.** A swap is the hard case. When `a1` and `a2` exchange emails in one flow, the state between the two writes breaks uniqueness. An ordinary database unique index checks every statement and would reject that flow. SQLite cannot defer unique checks, and Postgres can only with `DEFERRABLE`. So the engine must check uniqueness at commit, either by deferring the index or by checking itself before the index sees the writes. Otherwise uniqueness becomes the one promise checked earlier than the others. Under concurrent flows, the index still has to be the final arbiter.
6. **Absent values never collide: accept.** This matches SQL and is predictable. When absence should count as a value, the author makes it a stage and puts `unique` on that stage's subset, as with `Unsettled Insistences`. Document this.
7. **Whole-collection uniqueness: accept.** It adds no syntax: a collection field is compared like any other value. The cost is in the engine, which needs a canonical hash of the set, recomputed whenever a member is added. A unique `seq` field compares order as well.
8. **`unique` on a classification: accept.** It follows from the existing rules. Note that it is equivalent to one optional singleton subset per value, so the two features are consistent.

**2. Risks and failure cases**

- **Stage moves.**
  ```text
  a set of Applied Uses with
    unique learner and item
  ```
  Moving `u2` from Canceled back to Applied while `u7` is applied for the same pair fails at commit. That is correct. The error should name the move, not only the duplicate, because no field value changed.
- **Changing an existing value's type.** If the definition of `Name` changes to trim, rows already stored untrimmed can now be duplicates of each other, and the index is wrong. A change to a value type's normalization is a data migration, and the engine should re-check uniqueness at startup.
- **Combinations including an optional field.** In `unique person, kind, and target` with `an optional Target`, any number of untargeted reactions of the same kind are allowed. That may surprise the author, so the rule in point 6 must be stated prominently.

**3. Options the brief missed**

- **A seq field without repeats, reusing point 4.** A field seq's elements already take a per-element `with` block, and `unique` there means per owner:
  ```text
  a set of Quizzes with
    a seq of Questions with
      unique question
  ```
  This means no repeated question within one quiz. It adds no keyword, and it stays separate from `a unique questions seq of Question`, which compares whole sequences across quizzes. Top-level `seq` already has no repeats, because its members are identities.
- **Generated lookups.** Every uniqueness constraint should generate `find_by_email(&Email) -> Option<Account>` (and the same for each key combination). This is the payoff of turning the roughly 30 prose rules into declarations, and it is the same access path the planner uses.

---

## GPT-6.2 Astra

---

1. **Accept both forms.** `a unique Email` expresses a single-field constraint where the reader encounters the field. `unique person, kind, and target` makes clear that the three fields form one key. Accept either spelling of the final comma, print the Oxford-comma form consistently, and continue accepting existing declarations that repeat `and`.

2. **Accept subset-local uniqueness.** Reading `unique learner and item` under `Applied Uses` gives the reader the scope before the rule. The same form works for any named subset and makes `among` unnecessary. Returning a canceled use to Applied must check the pair again. A flow may cancel the current applied use and apply its replacement in either order, provided the final state satisfies the constraint. Use `Unsettled` when it represents the actual stage. If the model also stores an optional outcome, define what keeps the stage and outcome consistent.

3. **Accept type-defined equality.** Give policy names a specific value type if trimming is part of their meaning. A generic `Name` may serve other purposes where spaces matter. The engine’s stored index and Rust lookups must agree on equality, including for existing data. Changing normalization therefore requires rechecking stored values for newly equal keys.

4. **Accept per-owner scope.** If ingredient positions are unique within a recipe, two recipes may each have an ingredient at position one. Both the index and any single-result lookup must include the owning recipe.

5. **Accept uniqueness as a commit promise.** Two concurrent flows can each see an unused key, so enforcement must cover concurrent commits. An immediate index check can also reject a valid flow halfway through swapping two unique emails. Leave the index implementation open and require the committed result to satisfy the declaration. A conflict error should name the declaration and both members. Either member may already exist when a change of stage creates the conflict.

6. **Accept absent values skipping the whole key.** With `unique gathering and seat`, any number of attendees at one gathering may have no assigned seat. The planner can promise a single result only when every key component is present and the lookup includes the constraint’s scope. A search for unassigned attendees can return many rows.

7. **Accept whole-collection uniqueness.** For participant sets, equality ignores order. For sequences, it includes order and repetitions. An empty collection is present, so two conversations with empty participant sets collide. Enforce exact equality even if a hash accelerates the comparison.

8. **Accept uniqueness on classifications.** `a unique Medal is Gold, Silver, or Bronze` allows at most one member per medal and therefore at most three members when the field is required. That consequence is worth showing in the reference example.

**One additional option** is an ordered subset for a quiz’s questions. If each question belongs to one quiz, a position field with per-quiz uniqueness can also express the order. If quizzes share questions and each quiz controls its own order, consider an ordered set field with distinct members. `unique` on a sequence already compares whole sequences across owners. Reusing it to forbid repetitions within one quiz would make those two promises ambiguous.

---

## Fable 5.2

## 1. Recommendations by point

1. **Accept.** Use the classification list grammar, including whatever it decides about the final comma, so there is one list rule in the language. Also fix one modifier order (`an optional unique Email`).

2. **Accept; do not add `among`.** This is the existing subset rule, and stage blocks already hold what is true only in that stage. The error for a stage change should name the transition: "moving u2 to Applied, but u7 already has (Ari, HW3)".

3. **Accept, with one constraint.** Uniqueness should compare the stored representation, so the value type must normalize when it is built. A custom Rust equality over un-normalized bytes would disagree with the index. If an application needs "unique ignoring case, displayed with case", it declares two fields.

4. **Accept.**

5. **Accept, but define behaviour inside a flow.** Checking at commit allows swaps, but duplicates can exist mid-flow, and the planner assumes a unique lookup returns at most one row. A unique lookup that finds two should be a fault naming the constraint. Generated Rust should also expose a lookup by each unique key, so actions can refuse with a domain error ("email taken"); the promise is then only the backstop.

6. **Accept.** The rule is that a member is constrained only when it has every named value. See the first risk below.

7. **Change: drop it for now.** The survey found no use in about 30 rules, and `unique` on a collection field has three plausible readings:
   - no two owners have the same whole collection (the current meaning);
   - no element appears under two owners ("a learner is in at most one team"), which is the commoner need;
   - no repeats within one list.

   It also raises edge cases: whether two empty collections collide, whether a seq compares order, and whether fields on the set field take part. I would make it an error, with a `Rule:` line for the direct-message case, until a second real use appears.

8. **Accept as nothing special.** Don't forbid it, but don't feature it either. The valuable case is a classification inside a line (`unique person, kind, and target`). The modifier form will almost always be `an optional unique Medal is …`.

## 2. Risks

- **Absent values in a combination.**

  ```text
  a set of Uses with
    a Learner
    an Item
    an optional Section
    unique learner, item, and section
  ```

  Two uses for (Ari, HW3) with no section are both allowed. The author probably meant at most one. The checker should emit a note when a line names an optional field, pointing to the stage form.

- **Invisible equality.** "Names are unique after trimming" disappears from the specification. Changing the normalization later can also make stored data collide, which is a migration failure at startup.

- **Adding a constraint to a running application.** Existing duplicates make the next startup fail. This is the same class of problem as the incomplete singleton in brief 1c.

- **Distance.** A reader of `a set of Uses` sees `learner` and `item` with no uniqueness, and must find the stage block to learn the rule. I think this is acceptable, and generated documentation can list constraints per set.

- **Concurrent flows.** If two flows insert the same key, the loser must get the Promise 5 error, not a generic conflict.

## 3. Options the brief missed

- **Make every `seq` an ordered set.** A top-level `a seq of Comments` already cannot repeat. If a field `seq` follows the same rule, the quiz case needs no syntax. A list that really repeats, such as a playlist, becomes a seq of entries with their own fields. This removes a difference between the two uses of `seq`.
- **Element appears under at most one owner.** State it by making the membership its own set with `a unique Learner`. The proposal should give this as the guidance, because authors will otherwise reach for `unique` on the collection.
- **`unique` on a singleton's own field** should be an error, since there is nothing to compare.
