# v11 adversarial review: which small edits change the outcome?

The hardest v11 cases are not the long ones. They are one-line refactors that change **when a read happens**, **whether its absence drops a case**, or **who receives its failure**. Those changes can alter a successful answer or turn it into an internal error, with no obvious change at the call site.

Ranked by impact on state or answers, then by how easily an author could make the mistake. `src/` and `design/` citations are relative to `~/Dev/commons`. R/Q/F labels refer to [the v11 examples](language-v11-examples.md); section numbers refer to [v11](language-v11.md). Snippets are reduced translations or explicitly marked mutations, not observed compiler behavior. No builds were run. I take transactions, the split between declarative reads and steps, and compilation to Rust as fixed.

## 1. Moving a binding into `then` can leave subscriptions behind

**Where.** `src/compositions/forum/subscriptions.ts:59–67` joins `_getNodeByItem` and `_getConversation` before `.then(Subscribing.clearTarget(...))`. Purge deletes the post (`forum/purge.ts:7–11`); the delete reaction removes a childless node (`forum/posts.ts:61–78`). The prose explicitly requires root subscriptions to be cleared (`design/compositions/forum/purge.md:8–13`). Compare these two versions of R11:

```text
-- Mutation: rename R11 and put its one-use read next to its action.
reaction PurgeRemovesConversationSubscriptions
  when Trashing.purge(item)
  then
    if conversation = rootConversationOf(item)
      Subscribing.clearTarget(target: conversation)

-- Same name, but read the root before any purge cleanup.
reaction PurgeRemovesConversationSubscriptions
  when Trashing.purge(item)
  where conversation = rootConversationOf(item)
  then Subscribing.clearTarget(target: conversation)
```

**Why.** For a purged leaf root, the first version can commit without clearing subscriptions: `PurgeClearsCoreForumState` sorts first, and its depth-first delete cascade removes the node before the step reads it. With the original name (`PurgeClearsConversationSubscriptions`, which sorts before Core), the mistake is masked. The second version works under either name: all sibling `where`s materialize their cases first, and `clearTarget` takes a foreign conversation identity, even after its owner removes it. A snapshot proves what was present **then**, not that it is still a member when an action uses it. §9 already warns about a `then` read of a sibling's transitive write; merely listing the two actions does not explain the fix.

**Fix.** Keep the read in `where`, as in the second spelling. Make the warning name the triggering sibling, descendant write, and read site, and suggest the move **if the intended question is about trigger-time state**. Label the flow tree with “select all sibling cases” and “run steps” instead of just printing a sequential action list. Teach the two phases on this exact example, not on independent notifications. Separately, don't rely on the debug-only conflict check as a proof: it does not cover a skipped read or two removals of the same member; release also lacks the check for conflicting writes that debug does catch.

## 2. `exists` on a one-row query can abort instead of testing existence

**Where.** The home feed joins root presentation (`src/compositions/forum/feed.ts:9–42`); the root placement can outlive the deleted post (`design/compositions/forum/feed.md:11–18`). `_getPost` is actually optional (`src/concepts/posting/posting.mongo.ts:61–73`). In this mutation of F2, change only its cardinality on the concept side:

```text
-- F2 fragment, unchanged at the call site:
view thePostSummaryOf(item) : optional (author, content, createdAt, editedAt)
  include author, content, createdAt, editedAt from Posting.getPost(post: item)

-- Intended query:
getPost (Post) : optional (Author, Content, createdAt: Time, editedAt: optional Time)
-- Tempting tightening: “every Post has a summary”:
getPost (Post) : (Author, Content, createdAt: Time, editedAt: optional Time)
```

**Why.** On a stale, rightly kinded `item`, the first signature drops only the feed row. The second yields `PostNotFound` from the owner boundary and fails the entire request; a reaction caller faults. An `optional` view wrapper does not catch this, and neither does `exists Posting.getPost(post: item)` or `otherwise none`. §5 explicitly puts the boundary check before `otherwise`; it is not a refusal written in the query body. Conversely, by §3 a **missing argument** to that same required part in a declarative body can skip even the one-row call. A `none` and a present stale identity are not interchangeable. “Exactly one row” means on admissible inputs, not “this read cannot fail.” The type of a coded view makes this distinction (`Result`); the declarative call hides it.

**Fix.** Keep the optional query signature for the probe. Have the build flag an unproved owned-member read under `exists`, `no`, `otherwise`, or a nullable projection presented as a probe. Show the generated code and the call path, including through views; point to an optional query or an explicit earlier membership guard. Don't make all one-row queries into silent probes. E.g., where the read really is total *on members*, the explicit before/after is `exists Conversing.hasChildren(node)` → `node in Conversing.Nodes and Conversing.hasChildren(node)` if the intended test is “a live node has children” (`src/compositions/forum/posts.ts:71–75` has a node binding before testing children). The literal `exists` version would also be true for a present `false`.

## 3. Omitting `otherwise none` makes the gradebook ragged; projecting a nullable column does not

**Where.** `src/compositions/course/grades.ts:119–129` uses `whether(_getGrade(...))` inside every item's cell. `src/compositions/forum/threads.ts:42–54` keeps `parent` on every thread row, including the root, whose parent is null (`src/concepts/conversing/conversing.mongo.ts:69–75,103–110`). Compare F1 and these reduced thread projections:

```text
-- F1 mutation: dropping two words drops the whole ungraded cell.
include grade, score, status from Grading.getGrade(learner, item)
include grade, score, status from Grading.getGrade(learner, item) otherwise none

-- In a thread view, after `each t in Conversing.getThread(conversation)`:
parent = t.parent        -- drops root
include parent from t    -- keeps root with a null parent
```

**Why.** Neither version changes the declared cell shape or cardinality; the types don't enforce alignment with `items`. But one list no longer lines up with `items` for learners with missing grades. `include` on a missing *source lookup* filters; `include` of an optional *column* in a found row projects null. Similarly, after `g = Grading.getGrade(learner, item) otherwise none`, `include … from g` keeps the missing fields. Inlining `g` and dropping its fallback is not a name-only refactor (§3). The inbox uses both distinctions: `src/compositions/forum/notifications.ts:199–226` keeps each inbox entry and enriches it only when possible. Missing `link` or a deleted post must not erase the entry.

**Fix.** Require an explicit choice on a declarative binding that might drop a case. Reuse `otherwise none`; add `otherwise skip` for the existing implicit filtering behavior. Field projections from a known row remain projections, even if some columns are optional. For example:

```text
-- Current v11, valid but silently filters:
include author, createdAt from Posting.getPost(post: item)
-- Proposed, in publicThreadPosts (F2):
include author, createdAt from Posting.getPost(post: item) otherwise skip
-- Proposed, in the gradebook (F1):
include grade, score, status from Grading.getGrade(learner, item) otherwise none
```

Have the diagnostic show the two choices; it cannot infer which join the author meant. Regression examples: never-edited post, root with no parent, missing grade, retained notification with no presentation.

## 4. `after` changes the read, not just the rollback boundary

**Where.** R6 moves `NotificationQueuesEmail` after commit (`src/compositions/forum/notifications.ts:32–50`); `design/compositions/forum/notifications.md:23–27` says email failure must not retract an inbox entry. Now try the same one-word edit on R11 (`src/compositions/forum/subscriptions.ts:59–67`):

```text
reaction PurgeClearsConversationSubscriptions
  after Trashing.purge(item)
  where conversation = rootConversationOf(item)
  then Subscribing.clearTarget(target: conversation)
```

**Why.** An author trying to isolate a cleanup failure might expect the same cases, just committed separately. For a leaf root removed during purge, even the **first** possible committed state has no node: `where` finds nothing and the cleanup never runs. No failed action to report or retry. For email, `email = Authenticating.getById(user: recipient).email` is an execution-time read, not a captured address. Missing address means zero cases; queue refusal means a failed run with trace id, not retry and not a request error. `now` is the after flow's time; the bound input `at` is the original time. Runs have the stated trigger-call/name ordering and later runs can see earlier writes; this isn't a shared trigger snapshot or a guarantee of an outside effect.

**Fix.** Leave the execution model. Change the purge mutation's `after` back to `when`; keep `after` and the explicit trigger `at` in R6:

```text
after Notifying.notify(recipient, at) : (notification)
where email = Authenticating.getById(user: recipient).email
then Mailing.enqueue(key: notification, recipient: email, subject: "New Commons notification",
                     text: notificationMailText(notification), html: notificationMailHtml(notification), at)
```

Print “reads committed state when run; new `now`; zero cases is a no-op; failure is final” once per after branch in the flow tree or its legend. Include the wrong purge rewrite alongside the mail example. Specify which order, if any, is promised between runs from different triggering commits; don't let “in order” imply more than §4 states.

## 5. A guard that looks airtight can turn login into an internal error

**Where.** `src/compositions/access/auth.ts:30–44,105–113` grants the bootstrap role from a reaction on authentication. `src/concepts/roling/roling.mongo.ts:57–78` returns an existing role unchanged and checks duplicate grants. R3 argues that nobody holding `administer` implies nobody holding the role named administrator:

```text
-- R3, reduced; the count and capability guards are unchanged.
where
  Authenticating.getUserCount() is 1
  not Roling.hasCapabilityHolder(context: Hosting.forum(), capability: "administer")
then
  role = Roling.ensureRole(name: adminRole, capabilities: initialAdminCapabilities)
  Roling.grant(user, context: Hosting.forum(), role)
```

**Why.** Test with an existing one-user store in which the named role lacks `administer`, but the user already holds it. The guard passes, `ensureRole` does not repair capabilities, and `grant` refuses `GrantAlreadyExists`. This is a counterexample to the stated implication, not a claim that clean startup creates the fixture. In a request, a direct `grant` refusal would answer its code; here, login faults and rolls back. `on GrantAlreadyExists` under `Authenticating.authenticate` would be invalid as a handler for this refusal: it can handle only that action's own codes (§6). The clause about reaction handlers should also disambiguate `fail Code` under `after` or startup, where there is no enclosing request to answer.

**Fix.** For genuinely idempotent work, use the owner's idempotent action (as the task-list example already does) rather than claiming the precondition proves away the refusal:

```text
  role = Roling.ensureRole(name: adminRole, capabilities: initialAdminCapabilities)
  Roling.ensureGrant(user, context: Hosting.forum(), role)
```

That removes the duplicate-grant fault, **not** the missing-capability problem; bootstrap must separately validate or repair its named role if such a store is supported. Keep reaction defaults. Make the flow tree show *request → trigger → refusing descendant*, and reject/make explicit any attempted client error from a flow with no client. Demonstrate a handled expected refusal (`on ReleaseAlreadyExists: ignore` in R13) next to a real fault, rather than suggesting every listed refusal “cannot happen.”

## 6. Making an argument required can silently omit everyone assignments

**Where.** Seat claim and reinstatement pass `section` to `_getPublishedForAudience` (`src/compositions/course/assignments.ts:140–157`). The implementation deliberately takes `string | null` and returns `EVERYONE` even when the argument is null (`src/concepts/assigning/assigning.mongo.ts:331–338`); imported seats can have no section (`src/concepts/rostering/rostering.mongo.ts:175–185,192–206`).

```text
reaction ClaimedStudentSeatReceivesPublished
  when Rostering.claimSeat() : (kind, user, section)
  where
    kind is Student
    each assignment in Assigning.getPublishedForAudience(audience: section)
    not Assigning.isAssigned(assignment, assignee: user)
  then Assigning.assign(assignment, assignee: user, at: now)
```

**Why.** With an optional `audience` part, the call runs on `none` and returns everyone assignments. Change the part to required and v11 accepts the shown declarative call but substitutes an empty list: a sectionless student gets nothing. Move the same read to `for each` in steps and a required part instead needs narrowing; binding `section` with `otherwise none` is no help. Adding `exists section` just to appease the checker would delete valid everyone cases. The difference is in the callee's signature, not visible at the call.

**Fix.** Preserve the declaration: `getPublishedForAudience (audience: Section) : many (Assignment)` → `getPublishedForAudience (audience: optional Section) : many (Assignment)`. Warn when a maybe-missing argument implicitly skips a required-part call, especially one yielding a list (the empty result does not reach `otherwise none` as a missing row). Where skipping is intended, the current explicit spelling is to bind a present section first in the declarative body. Document this as a signature change that warrants reviewing old call sites, not merely a local type strengthening.

## 7. `is not`, `not (… is …)`, and `not predicate(…)` aren't interchangeable

**Where.** `src/compositions/access/policy.ts:248–284` keeps `authored` and `didNotAuthor` distinct: no post does not satisfy either. `src/compositions/tasks/lists.ts:96–104` matches `assignee: user`; `src/compositions/course/assignments.ts:102–116` tests section membership in targets.

```text
view authored(user, post)
  Posting.getPost(post).author is user

-- Tempting rewrite of didNotAuthor:
view didNotAuthor(user, post)
  not authored(user, post)

-- Preserve the original positive witness:
view didNotAuthor(user, post)
  author = Posting.getPost(post).author
  author is not user
```

**Why.** For a missing post with the actual optional query, `authored` is false. Negating the condition view is allowed and true; binding `author` first removes the case and gives false. Inlining the expression into the `not` is **rejected**, since §3 tracks maybe-missing operands on comparisons, even though `is` produces false when evaluated. The checker is protecting the expression, not a whole policy. Similarly:

| Expression | If `x` may be missing and is missing at runtime |
| --- | --- |
| `x is user` (`x` = task assignee) | Accepted; false |
| `x in targets` (`x` = student section) | Accepted; false |
| `x is not user` | Rejected without a presence proof |
| `not (x is user)` | Rejected without a presence proof |
| `not (x in targets)` | §3's maybe-missing comparison rule should reject it too; say so explicitly |
| `not` of a condition view containing either positive test | Accepted; true |

**Fix.** Keep the two-way distinction between inequality on present values and absence. Replace the negated view with the witnessed version above (or `exists author and author is not user` after keeping a nullable `author`). Put the matrix in the reference and qualify the principle: **direct** tests on maybe-missing values don't become true by accident; a predicate view deliberately collapses “no case” to false. Require checker examples for `and`/`or` narrowing and membership under `not`, not a ban on negating ordinary predicate views.

## 8. A kind-correct post is not necessarily a post that may be trashed

**Where.** `src/compositions/forum/moderation.ts:95–117` checks moderation and `_getPost` before `Trashing.trash`. Deleting a post intentionally does *not* require its continued membership for downstream cleanup (`src/compositions/forum/posts.ts:61–78`).

```text
-- Bad Q2 refactor: “the action checks its inputs.”
check mayModerate(user) otherwise Forbidden
Trashing.trash(item, by: user, at: now)

-- Q2, correct order:
check mayModerate(user) otherwise Forbidden
check item in Posting.Posts otherwise NotFound
Trashing.trash(item, by: user, at: now)
```

**Why.** The request decodes the right identity kind and Trashing checks that foreign parameter's kind, not its owner's membership. The first version can store trash for a nonexistent post (or refuse for a Trashing-specific reason), rather than answer `NotFound`. Moving the new check above moderation is also wrong: the original gives `Forbidden` to a non-moderator regardless of existence. Meanwhile a broad implicit member check would break `Tagging.clearTarget(target: post)` right after `Posting.delete(post)`.

**Fix.** Keep the explicit check in the shown order and keep kind-only cleanup. Elevate §9's unchecked-client-identity path to an actionable warning on the receiving call, with the owner set and a suggested check **after authorization**. Do not make it a blanket error: opaque external keys, intentional cross-concept references, and cleanup of deleted things are not mistakes. Have one example that warns and one that intentionally does not.

## 9. `each` freezes cases; `for each` snapshots a list when the step is reached

**Where.** `src/compositions/forum/resolutions.ts:23–34` clears the purged item's resolution and other questions it answers, explicitly excluding the item from the second branch. `Resolving.accept` can store a self-answer and `clear` refuses an absent resolution (`src/concepts/resolving/resolving.mongo.ts:24–42,57–60`). Compare two **mutations** of R10, both omitting the exclusion:

```text
-- Assume a sibling named PurgeClearsOwnResolution runs first and clears item.
reaction PurgeClearsQuestionsAnswered
  when Trashing.purge(item)
  where each question in Resolving.getQuestionsAnswered(answer: item)
  then Resolving.clear(question)

-- One reaction, sequenced:
reaction PurgeClearsResolutions
  when Trashing.purge(item)
  then
    if exists Resolving.getResolution(question: item)
      Resolving.clear(question: item)
    for each question in Resolving.getQuestionsAnswered(answer: item)
      Resolving.clear(question)
```

**Why.** For a self-answer, the first selection includes `item` before either sibling acts. The earlier sibling removes it; the later `clear` refuses and faults. Even if the siblings switch order, the second clear still refuses if both branches froze that case. In the step version the list is first read *after* the first clear, so no self-answer remains to iterate. This also exposes a smaller specification gap: §6 says the list is read once but doesn't explicitly say whether the `where` guard filters the whole list before the first iteration, or can see writes from earlier iterations.

**Fix.** Keep R10's explicit `for each question in … where question is not item` and its preceding `if`; with two sibling `where`s, retain the explicit exclusion there too. State that the loop header filters a list once at entry; a live check belongs in an `if` **inside** the body. For example, `for each question in questions where exists Resolving.getResolution(question)` tests at entry under the proposed rule; `for each question in questions` followed by an inner `if exists Resolving.getResolution(question)` retests just before each clear. Keep the two keywords; show the different snapshot points.

## 10. The same `NotificationNotFound` has two sources, and should have one public meaning

**Where.** `src/compositions/forum/notifications.ts:250–259,268–277` delegates mark/dismiss to Notifying. Its owner check deliberately gives the same code for a missing notification and another recipient's (`src/concepts/notifying/notifying.mongo.ts:61–83`; `design/compositions/forum/notifications.md:37–41`).

```text
  marked = Notifying.markRead(notification, recipient: user)
    on NotificationNotFound: fail NotFound
  answer (notification: marked)
```

**Why.** A reader may think `on` catches only errors declared in concept code, or the build may reject a declaration that collides with the generated one. §5 explicitly allows the concept to use the same code for an existing member, yet ends by saying concepts don't declare their own not-found refusals for their own identities. The needed interpretation is: unknown, correctly kinded ID fails the boundary; existing wrong-recipient ID fails in the owner; **both** match the single handler. An input of the wrong kind fails earlier with `BadInput`, not through this handler. Likewise, a preflight check returning a different code on unknown IDs would defeat the intended indistinguishability.

**Fix.** Keep the spelling and same-code handling; remove the contradictory absolute sentence and specify one public code with multiple diagnostic origins. Before (an erroneous migration): remap only a renamed owner code `on NotRecipient: fail NotFound` and leak generated `NotificationNotFound`. After: use the shown single handler on the shared code (or let it through unchanged for exact v11 naming parity). Add paired tests for a well-kinded missing ID and an existing wrong-recipient ID, and do not expose the origin in their client error payloads.

## 11. Q7 returns the seat ID, not the updated seat record

**Where.** `src/compositions/course/roster.ts:280–286` binds `.responds({ seat: dropped })` and answers `{ seat: dropped }`. `src/concepts/rostering/rostering.mongo.ts:209–219,385–395` returns a seat row, including `status: "DROPPED"`, beside `kind` and `user`. This isn't inferred from a name; it is the value returned by the action.

```text
-- Q7 as printed (after the permission check):
Rostering.dropSeat(seat)
answer (seat)

-- Preserve the action output and the wire key:
dropped = Rostering.dropSeat(seat)
answer (seat: dropped.seat)
```

**Why.** Both versions can pass “all answers have one type” when compiled independently. The v11 version answers the input ID, not the document; even the prose's assertion of parity misses it. This is the same wire trap as F3's `present : many (user)` versus binding `present` directly to a one-column many query: one answers `[{"user": …}]`, the other bare values (§3; `src/compositions/tasks/lists.ts:32–37`). Named parts at the call don't make the whole wire shape implicit.

**Fix.** Use the second version with a record-valued output part in the port. Check migrated requests against output fixtures, not just generated type consistency. Show the two one-column wire shapes side by side, and test `dropSeat` with a fixture that distinguishes the ID from the changed row. No new projection syntax needed.

## 12. Contextual words need a grammar rule, not a keyword blacklist

**Where.** `src/compositions/forum/moderation.ts:28–32` binds and answers `count`; `src/compositions/forum/resolutions.ts:36–48` consumes an input `answer`; notification enqueue itself uses a part `at` (`src/compositions/forum/notifications.ts:32–48`). The following have to coexist:

```text
view theOpenFlags() : many (target, count)
  each o in Flagging.getOpenTargets()
  readable(post: o.target)
  include target, count from o

-- Inside acceptAnswer(session, question, answer) at "/resolutions/accept":
resolution = Resolving.accept(question, answer, by: user, at: now)
answer (resolution)
```

**Why.** Reserving all those words breaks real names. But §2 also says a line starting with `on` or `otherwise` continues the previous line regardless of indentation. In an adapted view with a field named `on`, `on = c.createdAt` looks like a binding and the contextual rule suggests it should work; a literal implementation of continuation steals it. Step-leading `answer = …` has the same recognition problem unless the parser distinguishes binding and ending forms. These last two are lexical test cases, not names Commons uses in these endpoints.

**Fix.** Leave the real snippets unchanged. Replace the prefix-only continuation rule with “continue only a grammatical `otherwise` suffix or an `on Code:` handler of the preceding step”; distinguish `answer = expression` from `answer (fields)` by form. Example before/after: `on = c.createdAt` currently reads as either a continuation or a binding depending on which prose rule wins; under the proposal it is unambiguously a binding, while `on NotFound: fail Missing` remains a handler. Add grammar tests with `count` as a value and `count(flags)` as a list operator; no need to rename the wire fields.

## 13. Gradebook ordering is either misparsed or governed by two rules

**Where.** `src/compositions/course/grades.ts:112–129` sorts learner rows by `rosterName`. F1 has `order by` before bindings; §7 says facts, **then** `order by`, then `limit`/`offset`, but the spec's own gradebook example also places `order by` among facts.

```text
-- F1, reduced:
learners : many (learner, rosterName)
  each s in Rostering.getActiveStudents()
  order by s.rosterName
  learner = s.user
  include rosterName from s

-- One rule: a trailer on that body.
learners : many (learner, rosterName)
  each s in Rostering.getActiveStudents()
  learner = s.user
  include rosterName from s
  order by rosterName
```

**Why.** A strict parser rejects the published gradebook example. A permissive one needs a rule for whether a later filter, another `each`, or a nested field happens before sorting, and what keys are in scope. Sorting a list partway through a body should not become a new source-order effect in a declarative read.

**Fix.** Use the second spelling, including when the full `cells` field intervenes. Make sorting, then slicing, trailers on the completed cases of **that** view body (not the inner cell list); keep the specified stable ties. Correct both examples; no new construct.

## 14. Nullable and omittable are not the same request contract

**Where.** `src/compositions/course/notes.ts:95–126` requires `followUpAt` for Write and Revise. `src/concepts/noting/noting.mongo.ts:58–66,96–103` takes `Date | null`. A port that just sees `null` is likely to write:

```text
request writeStudentNote(session, learner, body, visibility, tags, optional followUpAt)
  -- permission and write steps
```

**Why.** §5's `optional` also accepts a missing key. This looks right in a typed client that always sends `null`, but accepts a request the original calls malformed. Conversely, decoding a required plain instant rejects a valid explicit `null`. The sweep's value-type workaround only works if the boundary actually lets a required type's codec consume a present JSON null.

**Fix.** No new DSL modifier if value types support that boundary. Before: `optional followUpAt`. After: `followUpAt: NullableFollowUp`, a required key whose value codec accepts a date or JSON null, with the corresponding owner part taking that same value type. State separately how omitted keys and present nulls reach the codec. Test both along with a real date. If custom codecs cannot consume null, record this as a genuine missing input shape rather than silently endorsing the optional translation.

## Five changes I would make first

1. **Make sibling selection and execution visible.** Print the phases and actionable read/write warnings with the real transitive paths. Use purge with a leaf root as the teaching and regression example; a rename should not quietly invalidate a cleanup.
2. **Surface the failure effect of one-row owned-member reads.** Diagnose implicit probes on unchecked membership and show which error crosses each view. Keep optional queries for probes; keep explicit errors for checked reads.
3. **Make row loss deliberate.** Require `otherwise skip` or `otherwise none` where a declarative binding would otherwise filter on absence. Preserve optional columns of present rows without ceremony.
4. **Teach `after` as a fresh read and a separate outcome.** Pair email with the broken after-purge example; label time, read phase, and final failure in the flow tree. Don't add a second transaction model.
5. **Trace refusals to their actual call and flow.** Teach action-vs-descendant handlers and validate idempotence claims with a concrete counterexample. Correct R3's `grant` explanation and specify which error endings are legal without a request caller.

## Would I teach it?

Yes, after the first three changes and corrections to the worked examples. I would rather teach a request as a short sequence of permission checks and actions than as several overlapping TypeScript branches. The declarative join in the gradebook and the small purge reactions are also worth keeping. But I wouldn't hand students the current examples as a reference: changing the placement of a line, a query cardinality, or an optional input can change a row into nothing or an ordinary answer into a fault. The core lesson should be two questions students can answer from the page: **when is this read made, and what does no result do here?**
