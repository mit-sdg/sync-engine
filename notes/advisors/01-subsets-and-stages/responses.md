# Advisor responses: subsets of subsets, and stages

Responses to `subsets-and-stages.md`, saved verbatim from each advisor's final reply.

---

## Opus 5.5

# Advice on subsets of subsets (Question A) and stages (Question B)

My two answers are linked. One sentence form, built on SSF's existing `or`, can state both "every Trusted User is Verified" and "every Grade is in exactly one stage". So I answer Question B first.

---

## Question B: stages

### 1. Recommendation

Take option 2. Give it the meaning **exactly one** and nothing else:

```text
a set of Grades with
  a Score
a set of Draft Grades
a set of Released Grades with
  a releasedOn Time
a set of Excused Grades

a Grade is Draft, Released, or Excused
```

The engine checks this at commit as a fourth promise. Reasons:

- **The data.** Every subset group in the 55-spec application is a stage group. The forgotten-removal bug in the brief is the most likely mistake in the largest use of subsets, and today nothing catches it.
- **No "exclusive but optional" variant.** If some members can be in no stage, that missing stage usually needs a name. With `Applied / Canceled Uses`, the uses that are neither should become `Pending Uses`. Naming them makes the state visible and makes the creating action decide where a new member goes. One meaning is smaller than two, and the English already reads as "exactly one".
- **It replaces many `Rule:` lines.** Combined with fields on subsets, it gives tagged unions, which cover many of the 54 either/or `Rule:` lines and much of the `optional` smell:

  ```text
  a set of Grants
  a set of Personal Grants with
    a user User
  a set of Shared Grants with
    a group Group
  a Grant is Personal or Shared
  ```

  "Each Grant has exactly one of user or group" is now checked.

### 2. Risks and failure cases

- **Overlap meant as "or both".** `a Member is Admin or Moderator` reads naturally, but it rejects a member who is both. The designer has to split the dimensions. The commit error should name the declaration and both subsets.
- **Creation.** Every action that creates a Grade must place it in a stage, in the same transaction. That is intended, but it surprises people. The error has to say "g1 is in no stage of `a Grade is Draft, Released, or Excused`", not something generic.
- **Kind hierarchies.** The Grants example is the "kind" pattern that one team member called a step toward OOP. Accept it when the subsets carry different required fields. Otherwise prefer separate concepts or sets.
- **Transitions are not covered.** "Released never goes back to Draft" stays a precondition or a `Rule:`. Don't let the form grow transition syntax.

### 3. Rejected

- **`Rule:` only.** It leaves the most common mistake unchecked.
- **A separate `exclusive` variant, or a keyword such as `stages`.** Either one adds a form, while this extends `or`.

### 4. Missed option

The **one-alternative case** of the same form. "Exactly one of {Verified}" means "must be Verified":

```text
a Trusted User is Verified
```

That is my answer to Question A.

---

## Question A: subsets of subsets

### 1. Recommendation

Take **option 2 for naming, with the one-alternative form above for containment:**

- **Names.** Every subset name is exactly "Qualifier Parent", where Parent is a top-level set or a parameter's implicit set. Qualifiers never stack, so the naming rule disappears.
- **Containment.** It is stated by a sentence, not by stacking names. That sentence is the same form as stages:

  ```text
  a set of Users
  a set of Verified Users with
    a verifiedOn Time
  a set of Trusted Users
  a Trusted User is Verified        ← checked: Trusted ⊆ Verified
  ```

- **No depth limit.** A sentence's subject may be any set, top-level or subset, so containment chains to any depth. That avoids the arbitrary limit the lead designer dislikes.
- **Late Released Grades** becomes a stage group inside a stage:

  ```text
  a set of Late Grades
  a set of Punctual Grades
  a Released Grade is Late or Punctual
  ```

  So stages are a reason to **drop** nesting by name. Once stages exist, nesting by name adds nothing.
- **Zero uses lost.** None of the 42 subsets in the real application nests, and no field is typed by a subset.

### 2. Risks and failure cases

- **It reads as automatic.** Someone may read `a Trusted User is Verified` as "trusting a user verifies them". The engine does not add the user to Verified; the trusting action must, or it must refuse. The commit error should say exactly that.
- **Statements that are wrong or say nothing.**
  - `a User is Verified`, whose subject is a top-level set, forces every user to be verified, which is almost certainly a mistake. Warn.
  - `a Trusted User is Verified` together with `a Verified User is Trusted` makes two sets equal. Warn.
- **Unclear qualifier meaning.** Without stacking, a subset's name no longer shows its place in a hierarchy:

  ```text
  a set of Late Grades
  a Released Grade is Late or Punctual
  ```

  A reader of `Late Grades` alone might think any grade can be late. The containment sentence must sit next to the declarations. A formatter could put it there.
- **Delete cascades.** Removing a user from Verified while they stay in Trusted fails at commit, and the engine never cleans up automatically. The action has to remove them from both. This is correct, but expect complaints.

### 3. Rejected

- **Option 1 (keep today's rules).**
  - Its naming rule tries to protect meaning by policing names. Its own author doubted it.
  - It is still misleading when there is no `Trusted Users`: `Trusted Verified Users` still reads as an intersection.
  - Nesting by name has never been used.
- **Option 3 (intersection).** It brings in computed sets, a new primitive that actions cannot write. Intersections belong in queries or in preconditions such as `where u is in Trusted Users and u is in Verified Users`.
- **Plain option 2.** It turns "every trusted user is verified" into an unchecked `Rule:`. That gives up a promise the structure can check cheaply.

### 4. Missed option

The brief never considered splitting **naming** from **containment**. Every option ties the hierarchy to the name. Once the hierarchy is stated by a sentence:

- the name stays two words,
- the depth limit and the naming rule both disappear,
- and stages and containment become one primitive: `a S is Q₁, …, or Qₙ`, where S is any set, each Qᵢ is a qualifier on S's top-level set, and every S is in exactly one Qᵢ.

---

## GPT-6.2 Astra

---

### A. Use flat, stored subsets (option 2)

Give every subset one qualifier and a top-level parent, including a parameter’s implicit set. Drop the hierarchy-wide qualifier rule. `Trusted Users` and `Verified Users` then name two independently maintained sets. To find users in both, a query can test both memberships. Ari’s result follows from those two facts, with no third membership for an action to maintain.

The strongest reason to choose this design is that SSF names have a single reading. The qualifier rule prevents one misleading spelling, but it also means that adding `Trusted Users` can invalidate an existing `Trusted Verified Users` declaration. None of the 42 observed subsets needed nesting. That makes the simpler grammar a reasonable choice, though the sample does not establish that containment is useless.

**What this gives up.** Suppose `Verified Users` requires a `verifiedOn` time and `Trusted Users` requires a `trustedBy` user. If trust requires verification, an action could revoke verification, leave trust in place, and commit. A prose `Rule:` documents the error but lets it through. This is a real loss of an enforceable guarantee.

I would reject both the current naming restriction and automatic intersection. Intersection answers “who is both trusted and verified?” It does not enforce “every trusted user is verified.” After the faulty revocation, the user simply drops out of the intersection while remaining trusted.

An option the brief misses is **explicit containment between flat names**. If an application needs that guarantee, a declaration such as `Trusted Users are a subset of Verified Users` could make the revocation fail at commit. It would also let the child keep a short name regardless of hierarchy depth. I would defer that form until there is a concrete use for it.

### B. Declare exactly-one groups structurally (option 2)

Use `a Grade is Draft, Released, or Excused` to group the corresponding named subsets. Define it to mean that **each Grade belongs to exactly one listed subset at commit**. Stage-specific fields stay on their subsets. The declaration says which states are valid. Actions still decide which transitions are allowed.

This catches two distinct mistakes. Creating a Grade without assigning a stage fails coverage. Adding it to Released while leaving it in Draft fails exclusivity. An action can remove Draft membership and add Released membership in either order within one transaction. A failed commit should identify the Grade, the group declaration, and the conflicting or missing memberships. A single-column representation is viable only if adding Released while still Draft produces the promised error. Silently overwriting Draft would hide the very mistake the declaration is meant to catch.

**Where it goes wrong.** Consider Upheld and Dismissed Reports. A pending report legitimately belongs to neither. An exactly-one declaration over those two outcomes would force a false outcome at creation. If Open is a real stage, include it. If the concept only records outcomes, a distinct form such as `a Report is in at most one of Upheld Reports or Dismissed Reports` expresses the intended constraint. I would add that weaker form when a specification needs it. Ordinary subsets should continue to allow overlap. The roughly 54 conditional or either/or rules are worth examining individually. A rule about which of two fields is present does not automatically call for a stage group.

I would reject prose alone for lifecycle partitions. They recur across concepts, and the engine can identify a specific invalid state at commit. I would also avoid making `or` imply a transition order or an initial stage. Neither follows from exactly-one membership.

**Stages do not require nesting.** If “late” means a release happened after a deadline, `Late Released Grades` can be a query over Released Grades and the relevant times. If lateness is independently recorded and can persist after the grade becomes Excused, a flat `Late Grades` subset preserves that fact. Only a requirement that *stored* Late membership must always imply Released membership calls for the explicit containment discussed in A. The evidence for stage groups is therefore stronger than the evidence for nesting, and each decision can stand on its own.

---

## Gemini 4 Neon

Analysis of [subsets-and-stages.md](brief.md):

---

## Question A: Subsets of subsets, and the qualifier naming rule

### 1. Recommendation
Keep subsets of subsets, but **decouple subset names from their parent** by allowing only single-qualifier names plus an explicit parent via `in` (Option 4 below):

```text
a set of Users
a set of Verified Users with
  a verifiedOn Time
a set of Trusted Users in Verified Users
```

**Reasoning:** The real problem in today's design is not nesting—it is encoding the hierarchy path into stacked-adjective names (`Trusted Verified Users`). Single-qualifier names with `in <Parent>` (reusing `in` from action preconditions) solve three things at once:
- **No arbitrary depth limit**, honoring the lead designer's principle (`a set of Core Users in Trusted Users` stays two words).
- **The qualifier naming rule disappears automatically.** Because every subset of `Users` has a single unique qualifier, stacked adjectives aren't valid syntax, eliminating the English-vs-SSF intersection illusion.
- **Clean composition with stages (Question B):** stage-scoped subsets (`a set of Disputed Grades in Released Grades`) stay short and engine-checked.

*(Pragmatic fallback: given 0 of 42 subsets currently nest, Option 2 is far better than Option 1 if you want zero new syntax today—and it stays forward-compatible with adding `in` later.)*

### 2. Risks and failure cases
- **Hidden parent at use sites:**
  ```text
  a set of Reports
  a set of Open Reports
  a set of Escalated Reports in Open Reports with
    an escalatedTo User
  ```
  In an action `resolve(r: Report)`, nothing in the name `Escalated Reports` reminds the author that removing `r` from `Open Reports` requires removing it from `Escalated Reports`. Commit still catches it safely, but the dependency is less visible at call sites than `Escalated Open Reports`.
- **Qualifier reuse across sibling parents:** You cannot define two different `Locked Assignments` subsets (one `in Published Assignments`, one `in Archived Assignments`) with distinct fields; you must pick distinct qualifiers (`Frozen` vs `Sealed`) or lift `Locked` to `Assignments`.
- **Preposition ambiguity & DAG temptation:** `in` can briefly read like domain membership (`Users in Organizations`) rather than subtyping (`within` is clearer, at the cost of a new word). Also, restrict `in` to a single parent (tree, not DAG) to avoid multiple-inheritance/intersection creep.

### 3. What to reject
- **Option 1 (stacked qualifiers + naming rule):** Leaks hierarchy into every identifier (`Disputed Released Grades`), breaks names when hierarchies evolve, and patches a lexical mismatch with a brittle non-local rule—while readers *still* misread stacked adjectives as AND.
- **Option 3 (stacked qualifiers as intersection):** Breaks SSF's core rule that `a set of` declares stored state. Required fields on a computed intersection would cause commit failures whenever orthogonal sets happen to overlap; fieldless intersections belong in queries, not state.
- **Option 2 (permanently forbidding nesting):** Imposes an arbitrary depth-1 ceiling to dodge a naming bug, pushing stage-scoped subsets back into unchecked `Rule:` lines.

### 4. Options the brief missed
- **Single-qualifier names with an explicit parent (`in` / `within`)**, recommended above.
- **Indented subset nesting under `with`**—worth noting only to reject, because indentation under `with` already means a set-valued relation field per member (`Recipes` → `Ingredients`), so reusing it would collide syntactically.

---

## Question B: Stages (exclusive / exactly one)

### 1. Recommendation
Add a **structural partition statement enforcing "exactly one"** that references full subset names (a refinement of Option 2):

```text
a set of Grades with
  a Score
a set of Draft Grades
a set of Released Grades with
  a releasedOn Time
a set of Excused Grades with
  a Reason
each Grade is in Draft Grades, Released Grades, or Excused Grades
```

**Reasoning:** Removing enumerations left a safety regression on the single most common subset pattern in real specs (most of the 42 subsets and many of the 54 either/or `Rule:` lines). Checking **exactly one** at commit catches both overlap bugs (forgetting to remove `Draft` on release) and gap bugs (creating a grade in no stage). Keeping `a set of` as the sole place subsets are declared preserves `seq` subsets and per-stage `with` fields without inventing a second declaration form, while full subset names (`in ...`) work uniformly for both adjectives and nouns.

**Interplay with Question A:** Stages are a **strong reason to keep nesting** (with flat `in` names). Because `optional` fields are discouraged, stage-dependent fields belong on subsets of specific stages (`a set of Disputed Grades in Released Grades with a disputeReason Text`). Conversely, a partition can target a subset (`each Graded Submission is in Passed Submissions or Failed Submissions`). Without nesting, those invariants fall right back into unchecked `Rule:` lines.

### 2. Risks and failure cases
- **Parameter sets and partial lifecycles:** `exactly one` breaks when a partition should not cover every member—especially on a parameter's implicit set:
  ```text
  concept Moderation [User]
  a set of Reports with
    a reporter User
    a target User
  a set of Warned Users
  a set of Banned Users
  each User is in Warned Users or Banned Users   ← forces reporters into a stage
  ```
  Similarly, `Settled / Satisfied / Exhausted Insistences` forces an artificial `Active Insistences` set if insistences start unresolved.
- **Boilerplate on fieldless stages:** Simple flags (`Active / Archived GradeItems`) require four lines and repeat each subset name twice.
- **Transition bookkeeping:** Because the engine never auto-cleans, moving a grade from `Released` to `Excused` requires explicitly removing `Released`, removing any child subset (`Disputed`), and adding `Excused`.

### 3. What to reject
- **Option 1 (`Rule:` line only):** Leaves "a grade cannot be both Draft and Released" unchecked, defeating commit-time structural verification right where enumerations used to protect it.
- **Bare-qualifier shorthand (`a Grade is Draft, Released, or Excused`):** Reads nicely for adjectives, but fails for noun qualifiers (`a Grant is User or Group` reads like "a Grant *is* a User" rather than `User Grant` vs `Group Grant`) and looks misleadingly like the removed enum syntax.
- **Exclusive-only (without `exactly one`):** Prevents overlaps, but still allows zombie members in zero stages.

### 4. Options the brief missed
- **Optional exclusion (`at most one`) reusing SSF's `optional` axis:** Allowing `each User is optionally in Warned Users or Banned Users` (or `... or none`) solves the parameter-set and `Settled/Satisfied/Exhausted` failure cases without forcing dummy initial sets, while keeping `exactly one` as the required default—mirroring required vs `optional` fields.
- **Inline stage blocks** (e.g., `each Grade is` followed by indented `Draft` / `Released with ...`), which eliminate name repetition for fieldless stages, though at the cost of a second way to declare subsets and awkwardness with `seq` stages.
