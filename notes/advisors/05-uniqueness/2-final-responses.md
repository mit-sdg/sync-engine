# Advisor responses: uniqueness, final check

Responses to `ssf-03b-unique-final.md`, saved verbatim from each advisor's final reply.

---

## Opus 5.5

**Accept with one small change.**

**The change:** make it explicit that rule 9 covers only a singleton's *own* fields. `unique` inside a set field's `with` block within a singleton (point 4, per owner) should stay allowed. Without that sentence, `a Blocklist with a set of Entries with unique word` reads as forbidden.

**Serious remaining concern: plain subsets and partial indexes.** For a classification stage, a partial index works: `WHERE status = 'Applied'` filters on a column of the same row. A plain subset such as `a set of Flagged Notes with unique learner` is different. Its membership is not a column on `Notes`, and its key, `learner`, is. No partial index can join the two. The engine has two choices:

- store plain-subset membership as a column on the parent row, or
- copy the key fields into the subset's table and keep the copies in sync.

This decision affects storage beyond uniqueness, so it should be made now rather than discovered in the indexing work.

**A smaller point:** the mid-flow lookup fault in point 5 can fire during a swap that would commit. If an action calls `find_by_email(e)` between the two writes, it sees both `a1` and `a2` and faults. That is defensible, because the duplicate is the flow's own doing. But the generated lookup's documentation should say so, so authors look up before swapping.

---

## GPT-6.2 Astra

---

**Accept with a change.** Make the scope part of every generated unique lookup and of the planner’s at-most-one guarantee. A lookup for `(learner, item)` in `Applied Uses` returns at most one member when both values are present. The same lookup across all Uses may also find several canceled uses. Likewise, a lookup by ingredient position must identify the recipe. A complete key establishes uniqueness only within its declared scope.

**Remaining concern:** `Username` and `UsernameKey` can drift apart. If an action changes the displayed username from “Alex” to “Sam” but leaves its key as `alex`, a second account can claim `sam`. Both keys are unique, yet both accounts display “Sam.” The example should say that every action changing the username must derive and store its key in the same flow. Promise 5 checks the stored keys; the action is responsible for their correspondence to the displayed names.

---

## Fable 5.2

**Accept with one change.**

**Change, in point 7:** the error's first pointer should be the membership form, not `a set of Learners with an optional Team`:

```text
a set of Memberships with
  a Team
  a unique Learner
```

In the usual case the element type is a parameter (`[Learner]`), which already has an implicit set, so a concept may not be able to declare `a set of Learners` with fields at all. The membership form works whether the element is a parameter or the concept's own set, and it uses the `unique` the author was reaching for.

**One serious concern, in the running-application paragraph:** the engine cannot know that a type's normalization changed, because that lives in Rust. After such a change, stored values keep the old form and new values get the new one. `"Ann "` (stored) and `"Ann"` (new) then both pass the index, so uniqueness is silently broken, with no startup error. Either:

- value types carry a declared version that the engine records and compares at startup, forcing a migration that rebuilds stored values; or
- the proposal says plainly that this case is undetected and is the author's responsibility.

I would take the first, since a promise that can break silently is worse than no promise.
