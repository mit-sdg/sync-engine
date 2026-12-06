# Advisor responses: fixed choices in signatures

Responses to `fixed-choices.md`, saved verbatim from each advisor's final reply.

---

## Opus 5.5

# Fixed choices in signatures: recommendation

## 1. Recommendation: Option 2, plus Option 1's tools and one guideline

**Adopt Option 2, with exact-match lists, alongside the existing tools.** Use this rule to pick between them:

- **Separate actions** when the choices take different inputs or produce different effects, for example `createCompetencyItem` and `createPointItem`.
- **One action with a stage choice** when it does the same thing for each stage and only the destination differs, for example `move`, `vote` or `setVisibility`.
- **A stage label output** whenever a query reports which stage a member is in.

**Why Option 2 is consistent with decision 3.** Decision 3 bans subsets as signature types for two reasons. A type like `sponsor: Verified User` would hide a runtime membership check, and it would bring in subtyping. Option 2's label does neither:

- `"resolved"` is a word, not a member. Whether it is valid is fixed when the spec is built and never depends on state.
- The label type is flat and closed: one type per stage sentence, so there is no hierarchy.

The exact-match rule matters here. If `to: Resolved or Archived` were allowed as a partial list, it would be a subtype of the full group, and subtyping would come back the moment a reaction passed a full-group value into it. To exclude a stage, write a condition with a refusal: `where to is not Open`.

**Why it beats Option 1 for reporting.** The data shows that "which stage is this in?" is the most common choice by far (22 `status` fields). One query per stage multiplies queries and makes the client merge the results. Leaving it to each composition to turn memberships into strings spreads one fact across many places. Tying the label to a stage sentence also gives two guarantees that a string never had, both already checked at commit:

- **Totality:** every member has a label.
- **Exclusivity:** a member never has two labels.

**Why it beats Option 1 for choosing.** "React to any vote" becomes one pattern on `vote`, and "react to an upvote" becomes a match on a value: `vote (direction: Up)`.

**Clients.** Generated types are `"applied" | "canceled"`. Because a subset is always one qualifier, the wire spelling is just that word in lowercase.

**Implementation suggestion.** Don't have the engine bind a label column to a particular member column in the row. Instead, generate a Rust enum for each stage sentence plus a `stage_of(member)` helper. The query code returns the enum. The engine checks the vocabulary, and the helper makes "computed from membership" the easy path.

**The ~70 string fields, mapped:**

| Field | Count | Becomes |
| --- | --- | --- |
| `status` | 22 | stage label outputs |
| `kind` | 18 | stages with their own fields: separate creation actions, plus a `kind: Competency or Point` label output |
| `method` | 7 | the same stage group as `kind` (this removes the one remaining enumeration) |
| `role` | 5 | a set (`Role` identities) |
| `visibility`, `audience` | 3, 2 | stages with a `move`-style action |
| `scope` | 12 | sort case by case; the leftovers are opaque value types |

## 2. Risks and failure cases

**A. Choosing a stage that needs its own data.**

```text
a Grade is Draft, Released, or Excused     -- Excused has a Reason
set (grade: Grade, to: Draft, Released, or Excused)
```

Choosing `Excused` has no `Reason` to store. The author ends up with an optional input or a dummy reason. Mitigation: have the build warn when a chosen alternative has a required field whose type appears in no input. That warning points the author back to separate actions.

**B. Nested stage groups give partial labels.**

```text
a Task is Open or Done
an Open Task is Assigned or Unassigned
_tasks () : many (task: Task, status: Open or Done, assignment: Assigned or Unassigned)
```

`assignment` has no value for Done tasks, so the language now needs optional outputs. The flat view a client probably wants, "Assigned, Unassigned, or Done", can't be written at all. Decide this now: either allow optional label outputs, or allow a label over a full stage tree (leaf names only).

**C. Labels crossing concepts.** Voting's `Up or Down` flows into Karma's `Positive or Negative`. Under decision 4, are generated label types equal when their word sets are equal? I'd say yes, structurally, because that matches the wire. Even so, mapping one word set onto another needs a value-mapping construct in the composition language. That is new pressure on a language that isn't designed yet.

**D. Renaming a stage.** Every signature that lists its words breaks. That's a feature, since the build catches it, but long groups repeated across ten signatures read heavily.

**E. Orthogonal groups whose words collide.** If two stage sentences about one set share a word, a list may match more than one sentence. Rule: the list must match exactly one sentence's word set, in any order; otherwise the build fails.

## 3. What I'd reject

**Option 3, free-standing lists.** It brings back the enumerations decision 1 just removed, inside signatures. Authors would report `status: Open or Done` with no subsets behind it, and the state would stop being the source of truth. That breaks the "no free-standing list of values" property that makes Option 2 safe. The genuinely state-free choices are rare and already have a home:

- `_feed (order: SortOrder)` with a Rust enum, or
- `_newest` / `_oldest` as separate queries.

**Option 1 alone.** It fails the "pleasant to use" principle exactly where most of the data sits, which is reporting.

**Partial lists and a `stage of Use` spelling.** I'd reject both in Option 2's first version. Partial lists bring back subtyping (section 1). `stage of Use` is a new keyword, and writing the words out documents the signature better.

## 4. What the brief missed

- **Choices as query filters.** Something like `_uses (learner, status: Applied or Canceled)` falls out of Option 2. Decide whether a filter takes one value or a set of values; a set of values is again a step toward partial lists.
- **Exporting opaque Rust enums to clients.** If an opaque value type is a serde-serializable Rust enum, the code generator could publish its variants as a client union type. That gives `SortOrder` good client types without Option 3, and the specification stays silent about what values are valid, as intended.
- **The one-alternative case.** `a S is A` creates a one-word label type. It's harmless, but say whether it's allowed. Since you want no arbitrary limits, allow it.
- **Reaction patterns on choice values.** Option 2 makes matching on a literal like `direction: Up` a core need of the composition language. Design that early.

---

## GPT-6.2 Astra

---

**1. Recommendation.** Adopt option 2 with one change. Let a signature refer to a declared stage sentence instead of repeating its alternatives. Use the reference in two ways. On input, it identifies the legal choices. On output, it also identifies the member whose stage the engine reads. The stage sentence remains the single place that declares the alternatives.

For example, `_uses` could return `use`, `days`, and `status` in one row, with `status` declared as the stage of that row’s `use`. The exact-one constraint gives every use in a committed snapshot one answer. The query can return applied and canceled uses together, with the same filtering, ordering, and pagination across both. There is no second status field to keep in sync.

This preserves decision 3. An `Applied Use` would be a promise about a particular member’s current state. The value `"applied"` reports an observation, and a later transition leaves that observation meaningful. Likewise, `move` can accept `"archived"` as a destination while taking an ordinary `Note`. The boundary validates the destination label. The action checks whether this note may move there, performs the change or refuses, and the engine checks the state promises at commit.

Use a choice input when all alternatives express one operation with the same inputs and contract. A single `vote` action makes a reaction to *any vote* easy to express if direction is the only difference and the concept already classifies votes by direction. Keep separate actions when their requirements differ. `createCompetencyItem` can require criteria and `createPointItem` can require a maximum. A reaction interested in either creation must match both actions. That cost is preferable to making each caller discover which fields its chosen method requires.

**2. Risks and failure cases.**

- **Ambiguous source.** Suppose a comparison query returns `original: Use`, `replacement: Use`, and `status: Applied or Canceled`. Both uses satisfy the declaration and can have different stages. Binding the output to `replacement` resolves this. A set can also have two independent stage sentences, such as one for workflow and another for visibility. Where the member alone leaves the sentence ambiguous, require the author to identify it.
- **Accidental compatibility.** Two concepts can both say `Open or Closed` and mean different things. Generate one Rust representation per declared stage group and reuse it wherever that group appears. Apply the existing representation-equality rule when wiring reactions. Equal JSON spellings alone provide no basis for implicit conversion. A reaction translating between distinct groups should supply the mapping.
- **Client evolution.** Publish the wire strings in the HTTP schema so generated clients can offer a closed choice type. Reject an unknown input at the boundary. Adding a stage can break an older client that exhaustively handles query results. Renaming a subset can also break clients if wire labels follow subset names. Treat the published labels and their evolution as API decisions.

**3. What I would reject.** Option 1 alone puts the cost of reporting on every consumer. Splitting a mixed result across stage-specific queries complicates pagination, and independently translating memberships into strings lets endpoints disagree. Option 3 puts a new enumeration wherever a signature contains a list. Two signatures can then drift without an explicit decision to change their contract.

I would audit the roughly 70 string occurrences by meaning before migrating them. Start with query statuses backed by an exact-one sentence, where the source and benefit are clear. Staff-created roles should cross the boundary as role identities. Grading methods that require different creation data belong in the corresponding actions. Inspect `kind`, `scope`, `visibility`, and `audience` individually. Their names and counts do not establish that their values are fixed or that they describe a member’s stage.

**4. A missed option.** A genuinely fixed, stateless choice can use a named opaque value type with a Rust representation that validates input and exposes its wire alternatives to client generation. Feed order is a good example. Newest-first and oldest-first are requests about how to read the same feed. Creating subsets solely to represent them would misdescribe the state. This approach leaves that small vocabulary in Rust, with an explicit schema needed for precise clients, while keeping state-derived vocabularies in the specification where the engine can check them.

---

## Gemini 4 Neon

Based on [fixed-choices.md](brief.md), here is my analysis.

---

### 1. Recommendation

**Adopt Option 2 (stage-bound choice lists in signatures)**, with two refinements:

1. **Validate against any stage sentence in the concept**, not only a stage sentence on a co-occurring parameter in the same input/output tuple. Otherwise legitimate signatures fail because the entity set isn't in the same tuple:
   ```text
   a Post is Public, Course, or Private
   create (author: Author, body: Body, visibility: Public, Course, or Private) : returns (post: Post)
   _count (author: Author, visibility: Public, Course, or Private) : one (count: Count)
   ```
2. **Generate one Rust enum per stage sentence, and match choices structurally across concepts** (by exact label set, inserting trivial generated glue at reaction boundaries). Otherwise Decision 4's nominal Rust type equality will reject passing `Competency or Point` from one concept into another concept's matching stage choice.

**Why this fits the language:**

- **Minimal and faithful to Decisions 1 and 5:** Zero new keywords, zero free-standing enumerations. Every closed choice remains grounded in subsets and a stage sentence, keeping state and signatures synchronized from a single source of truth.
- **Compatible with Decision 3:** `status: Applied or Canceled` is *not* a subset-refined entity (`use: Applied Use`). It is an immutable tag value naming a partition branch, so it introduces no subtyping and no hidden mutable-state membership check.
- **Accounts for almost all 69 real-world string fields:** `role` (5) becomes a set (`a set of Roles`). The remaining 64 (`status` 22, `kind` 18, `scope` 12, `method` 7, `visibility` 3, `audience` 2) are entity classifications. Modeling them as stage sentences + Option 2 handles unified query outputs, query filters, and uniform-field inputs (`create`, `setVisibility`) without action explosion, while preserving separate actions where behavior or required fields differ (`upvote`/`downvote`, `createCompetencyItem`/`createPointItem`).
- **Clean HTTP and reaction story:** Wire formats compile to closed JSON string unions (`"applied" | "canceled"`) with boundary validation and typed clients. Reactions can query once and branch exhaustively on the returned stage (e.g., dispatching `Competency` vs. `Point` to separate actions in another concept).

---

### 2. Risks and failure cases

1. **Per-stage required fields don't fit unified rows or transitions:**
   ```text
   a set of Grades with
     a Score
   a set of Draft Grades
   a set of Released Grades with
     a releasedOn Time
   a set of Excused Grades with
     a Reason
   a Grade is Draft, Released, or Excused

   _grades (student: Student) : many (grade: Grade, score: Score, status: Draft, Released, or Excused)
   ```
   Option 2 reports `status`, but cannot include `releasedOn` or `reason` in the same row without optional fields (undermining per-stage required fields) or extra queries. Similarly, `move (grade: Grade, to: Draft, Released, or Excused)` breaks down because each target stage needs different inputs—separate actions (`release`, `excuse`) are still required.

2. **Repetition and churn on larger lifecycles:**
   ```text
   a Submission is Draft, Submitted, UnderReview, RevisionRequested, or Accepted

   _all (course: Course) : many (sub: Submission, status: Draft, Submitted, UnderReview, RevisionRequested, or Accepted)
   _byStatus (course: Course, status: Draft, Submitted, UnderReview, RevisionRequested, or Accepted) : many (sub: Submission)
   ```
   Repeating 5 alternatives across every signature reads poorly, gives no canonical name for generated client/Rust enums, and forces multi-place edits whenever a stage is added.

3. **Stateless choices have no backing subsets:**
   ```text
   _feed (order: Newest or Oldest, window: Day, Week, or AllTime) : many (post: Post)
   ```
   Neither parameter partitions state. Option 2 forces either 6 queries, opaque Rust-backed value types (`Order`, `Window`) whose allowed values vanish from the spec, or—worst—authors inventing dummy subsets just to unlock choice syntax.

4. **Surface confusion with Decision 3:** Because `Open` names a subset qualifier in state and a tag value in `to: Open or Done`, readers may wonder why `to: Open or Done` is legal while `task: Open Task` is not.

---

### 3. What I would reject, and why

- **Reject Option 1 (existing tools only):** Splitting `_appliedUses` / `_canceledUses` breaks unified sorted/paginated queries and explodes combinatorially under orthogonal classifications (`Draft`/`Published` × `Public`/`Private` = 4 queries; `create` with `scope` × `visibility` = 4–6 actions). In practice, authors will escape to opaque strings, reproducing the exact ~70 undocumented `String` fields you have today.
- **Reject Option 3 (free-standing choice lists):** Decoupling signature choices from stage sentences invites silent drift (`Applied or Canceled` in state vs. `Active or Cancelled` in a query), reopens enumerations through the back door (authors storing opaque Rust enums instead of subsets), and encourages flag-driven actions (`vote(item, voter, direction: Up or Down)`) over crisp domain actions.

---

### 4. Options this brief missed

1. **Named stage classifications (derived stage value types):** Extend stage sentences to optionally name the partition—e.g. `a Grade's Status is Draft, Released, or Excused`—still backed purely by subsets with nothing extra stored. Signatures then write `status: Status`, eliminating repetition for large lifecycles and supplying canonical Rust/client enum names. (Tradeoff: adds a small piece of state syntax that must stay visually distinct from stored fields.)
2. **Stage-branched (discriminated union) query outputs:** Let a query return a tagged row per stage carrying its stage-specific fields—e.g. `Draft (grade, score) | Released (grade, score, releasedOn) | Excused (grade, score, reason)`. This directly solves the per-stage-field reporting gap in Failure Case 1 for HTTP clients, at the cost of richer query/codegen support.
3. **Trigger disjunction in the reaction language:** To let one reaction respond to *any* vote without collapsing `upvote`/`downvote` into a flag-driven `vote` action, support matching multiple actions in reactions (e.g., `when Voting.upvote or Voting.downvote`). That solves the reaction ergonomics problem in the right layer.
4. **Signature-only closed value types:** If stateless choices like `_feed (order: Newest or Oldest)` prove common despite being absent from the 55-concept data, allow declaring a closed value type (e.g., `Order is Newest or Oldest`) usable *only* in signatures and forbidden as a state field—preserving Decision 1 without forcing fake subsets.
