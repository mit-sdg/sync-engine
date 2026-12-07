# Responses: the composition language

## Round 1 (v4)

### GPT-6.2 Astra

Keep the hybrid. Q9 is the strongest teaching example: a student can point to the line that distinguishes a missing post from somebody else’s post, and can change one without changing the other. R11 makes the case for declarative heads just as well: capture the conversation *when the purge happens*, not whenever cleanup happens to reach the subscription code. I would fix the following before teaching v4.

### Must change, ranked

1. **Specify what survives a refusal.** `ignore` cannot manufacture an action output. Nor should an `on Forbidden` under one action accidentally catch a `Forbidden` raised by a downstream reaction. Both affect whether earlier writes can commit.

   ```text
   before: id = C.create (…)       after: C.create (…)     -- output unused
             on Exists: ignore              on Exists: ignore
           D.use (id)
   ```

   Reject `ignore` on an output-binding call unless the language supplies an alternative value; I would just reject it. A handler catches only its named call’s **own declared refusal**. Undo that call’s writes before entering *any* handler; there is no success trigger. An unhandled refusal from a descendant aborts the whole flow. Thus `answer error` can keep an earlier audit write, but cannot commit half a refused action. Implement with a call savepoint or enforce refusal-before-write. Faults always win.

2. **Distinguish a one-column value from a client object with one field.** Section 3 says one column becomes the value; F3 promises `[{user: …}]`, not `[userId]`. This is observable on the wire. Specify what names survive at a response boundary.

   ```text
   before: present : many (user)    -- list of IDs or list of objects?
   after:  present : many (user)    -- nested shape: [{user: id}]
           ids = holders (…)       -- one-column call in an expression: [id]
   ```

   This needs a rule, not another keyword: a declared response shape retains its field names; scalar projection is an expression convenience. Specify `answer <view call>` accordingly. Also enforce cardinality in both directions: a second case in an `optional` or exactly-one view is a fault, not “take the first.”

3. **Make `after` bounded and honest about delivery.** Reject cycles containing an `after` edge too. Moving one edge to another transaction turns recursion into an endless succession of successful commits; it does not establish termination.

   ```text
   before: after A.x → B.y; when B.y → A.x     -- passes the stated cycle test
   after:  build error: A.x → B.y → A.x (crosses commit)
   ```

   “Once per triggering call” also needs a crash contract. Either call it best-effort, or persist the pending invocation atomically with the trigger, with a stable invocation key. Order multiple calls by occurrence, then reaction name per call. Distinguish recovery of pending work from retrying a known failure. For guaranteed mail, `when … then Mailing.enqueue` with transactional queue storage and post-commit delivery is different from best-effort `after … then Mailing.enqueue`: the mail concept cannot retry work it never received.

4. **Provide a literal for deliberate absence.** Commons `tasks/tasks.ts` creates a task explicitly unassigned. V4 can preserve a failed lookup but gives no expression for passing absence directly.

   ```text
   before (Commons): assignee: null
   after (.sync):    Tasking.create (…, assignee: none, …)
   ```

   Type `none` only where an optional value is expected; don’t require a fake lookup or Rust computation.

### Should change

- **Make binding visibly different from testing.** `if name = lookup` looks exactly like comparing an already-bound `name` with a query result. Use `if let post = Posting.post (…)` for introduction and reserve `if post = …` for equality. Show `exists` on optional and many results: present-but-false is present, an empty list has no rows.
- **Test absence in permissions, not just projections.** `not isMentionedIn` in R4 admits a subscriber whose account is missing; the original required an account. Preserve that with a positive binding of the subscriber’s username before testing non-mention. Likewise show whether `not optionalBoolean()` passes on absence. A shorter rewrite that changes who gets notified is not parity.
- **Keep name order as a tie-breaker, not a correctness claim.** Materialize owned head cases and loop inputs in stable order before mutating; then depth-first dispatch compiles to ordinary Rust. Two write-only siblings can still set conflicting values or make each other refuse. Describe warnings as hints, not proof of independence. The static tree shows *possible* duplicate work; a runtime trace shows actual duplicates. Keep `after` failures out of the originating request’s error type.
- **Close the evidence loop.** R12 preserves rejection but not immediate session termination; if `Sessioning.end` has observers, a timer is not equivalent. Show the explicit expired-session branch ending in `answer error Unauthorized` where that behavior is required. Also show how the Commons `"forum"` context type-checks under identity-only parameter bindings; a string constant is not a forum identity.

**Nits.** Specify stable sort ties and first-occurrence order for `distinct`. Allow omitted `select` to mean the loop variable, as F2’s `count` example already assumes.

**Section 11:** (1) Yes to the split and heads-first order, with the ordering caveat above. (2) Yes to refusal propagation and flow-tree reporting, with direct-call handlers. (3) Both exits are needed; I’d spell the exceptional one `commit error Code` so its distinguishing effect is visible. (4) Yes to isolation, not to an unstated delivery guarantee. (5) Yes to one `view` with `.concept` cardinalities. (6) The examples cover the major forms; the concrete parity and shape gaps above matter more than restoring labeled branches.

**Verdict: NOT HAPPY**

### Gemini 4 Neon

v4 is very close to a language I would gladly teach and build—cutting 632 lines of Commons TypeScript down to 264 clear, readable lines is strong evidence that the hybrid design works. Five semantic issues keep me from calling it ready today.

---

### Must change

#### 1. Fix absent-value comparisons (`none != none` is currently `true`)
Section 3 makes `=`/`<`/`>`/`in` false and `!=` true on absent values. That makes `none != none` **true** (saying two absent optional fields differ!), omits `<=`/`>=`, and lets `not (a < b)` disagree with `a >= b`. Match compiled Rust `Option<T>` for equality, and reject ordered comparisons on absent values at compile time.

```text
-- Before (v4): none != none is true; score < passing silently false if score absent
check oldCategory != newCategory otherwise Unchanged
check student.score < passing otherwise Passed

-- After: Option equality (none = none is true, none != none is false, none = v is false);
-- <, <=, >, >= require non-absent values (compile error otherwise)
check oldCategory != newCategory otherwise Unchanged     -- false when both absent
if score = student.score where score < passing ...
```

#### 2. Restore sibling write/write warnings for non-commuting writes
v4 dropped *all* write/write warnings to fix R4's false alarms (`Notifying.notify`), but now two sibling reactions can silently overwrite the same field in alphabetical order—contradicting Section 9's claim that "the build warns where order could matter."

```text
-- Before (v4): no warning; winner depends on alphabetical name!
reaction ASetActive  when Foo.run (x)  then State.setStatus (x, status: Active)
reaction BSetClosed  when Foo.run (x)  then State.setStatus (x, status: Closed)

-- After: warn on sibling writes to the same concept unless the actions commute
-- (additive set inserts like Notifying.notify and idempotent clears commute; field sets do not)
```

#### 3. Require explicit refusal handling in reactions (keep default propagation in requests)
Propagating refusals by default in `request` is great. Propagating them silently in `when` reactions lets a reaction in another file unexpectedly break an unrelated request's public API (e.g., `Assigning.assign`'s `ReleaseAlreadyExists` leaking out of `Assigning.publish`).

```text
-- Before (v4): compiles silently; Publish request now fails with ReleaseAlreadyExists
reaction PublishedAssignmentAssignsAudienceStudents
  ...
  then Assigning.assign (assignment, assignee: student.user, at)

-- After: reactions must handle every refusal of actions they call
  then
    Assigning.assign (assignment, assignee: student.user, at)
      on ReleaseAlreadyExists: ignore   -- or: on ReleaseAlreadyExists: fail ...
```

#### 4. Make `: (fields)` views statically total (never a runtime fault)
Section 7 says a `: (fields)` view that yields no row is a fault. Do not turn a missing row into a 500 error: reject `for each`, `where`, and bare fallible lookups at the top level of `: (fields)` views. (Every real `: (fields)` view in the examples—`threadStats`, `theGradebook`—already obeys this!)

```text
-- Before (v4): compiles, faults at runtime if post missing
view postInfo (post) : (author, title)
  p = Posting.post (post)
  include p

-- After: compile error; must be `: optional (author, title)`
```

#### 5. Rename `answer error` to make commit explicit, and tighten `on Code: ignore` + `after` rules
- `answer error Code` hides that it **commits** writes (students will treat it as verbose `fail`). Rename it to `commit error Code`.
- Clarify `on Code: ignore`: disallowed when the call binds a variable (`x = Act(...)`), and note it requires per-call savepoints in the engine.
- Extend cycle checking to `after` chains (currently only `when` cycles are errors, so `after` cycles can spawn infinite flows), and state whether nested `after` flows run depth-first or breadth-first and whether one `after` failure still lets its siblings run.

```text
-- Before (v4): looks like fail, actually commits!
answer error InvalidPassword

-- After: unmistakable
commit error InvalidPassword
```

---

### Should change

1. **Require explicit types on `computation` inputs.** Section 8 writes `computation notificationMail (kind, subject) : (text: MailText)` without input types, while the examples write full types on every computation. Because computations generate a Rust `Computations` trait, requiring explicit input and output types avoids fragile whole-program inference.
2. **Clarify call argument shorthand.** Section 7 writes `postSummary (c.item)` while Section 3 says only a "bare name" omits the parameter label. Explicitly allow `row.field` to match parameter `field` (or positional shorthand for 1-parameter calls).
3. **Add `limit` / `offset` and multi-key `order by` to views.** Section 5 introduces `limit = 20` on requests, and forums routinely sort by `(pinned descending, createdAt descending)`, yet Section 7 supports neither.
4. **State all `answer` statements in one request must share one type**, and consider whether `on Code:` allows an indented block (for fallback steps) as well as a single step.

---

### Nits

- **Section 3 leftover phrasing:** "anywhere else (a condition, an answer field, a view field)"—since views no longer have `select`, every field in a view is a binding (`otherwise none` keeps it absent; bare lookup drops the row). Drop "a view field" to avoid contradicting Section 7.
- **Section 9 stale-head warning gap:** If Reaction A's head reads `Posting` and its body calls `Notifying.notify(subject: post)` while sibling B deletes `post`, the warning doesn't fire (A's body doesn't write `Posting`). Document this limit or flag deleted-identity uses in the flow tree.
- **Two `for each` layouts:** Unindented in heads/views, indented in step blocks—both read well, just teach the rule explicitly in one sentence.

---

### Answers to Section 11

1. **Split & order rule:** The declarative-head/view + sequential-body split is **spot on** and fixes almost every MIT student pain point. Reading sibling heads first then bodies in name order is a good pragmatic model (solves R11 cleanly), *once* non-commuting write/write warnings return (Must #2).
2. **Refusal defaults:** Keep default propagation in requests; require explicit handling in reactions (Must #3).
3. **`fail` vs `answer error`:** Both are needed (failed-login counters, audit logs), but rename `answer error` to `commit error` so committing on error can never be accidental (Must #5).
4. **`after` reactions & outside world:** Good for isolating non-critical follow-ups from rolling back their trigger, **not sufficient alone for reliable outside-world work** unless `after` triggers are durably persisted across crashes. (Ironically, writing to a durable `Mailing` outbox in a `when` reaction with `on ...: ignore` is safer against crashes than an in-memory `after`.)
5. **Unified `view` with signature header:** **Strong yes.** Unifies Commons' views, conditions, and formers cleanly and matches `.concept` syntax; pair with Must #4 so `: (fields)` is statically total.
6. **Gaps & readability:** Add `limit`/multi-key `order by` (Should #3), clarify `c.item` argument shorthand (Should #2), and fix Section 3's absent-value rules (Must #1). Otherwise, the examples read dramatically better than the TypeScript originals.

---

### Verdict: **NOT HAPPY** (close—fix Must #1–#5 and I am enthusiastically HAPPY)

### Opus 5.5

## Review of composition language draft v4

### Must change

**M1. Comparing with a missing value can let a request through by mistake.** Under v4, a missing value makes `=` false, which is safe in a `check`. But it makes `!=` true, so a `check` can pass when something isn't there:

```text
check Posting.post (post).author != user otherwise CannotFlagOwnPost   -- missing post: passes, and the flag is filed
```

The same happens with `where watcher != owner` when the owner is missing: everyone is kept. A student reads `!=` as "not equal", not as "not equal, or missing". Fix: `=`, `in`, and conditions stay false when a value is missing. `!=`, `<`, `<=`, `>`, `>=` on a value that may be missing become build errors until the author says what missing means:

```text
-- before
where watcher != owner
-- after
where no owner or watcher != owner        -- or bind owner in the head, so a missing owner drops the case
```

This removes the last rule that depends on whether a lookup is written inline or bound to a name first.

**M2. An unhandled refusal in a reaction should be a fault, not an answer code.** Under v4, it fails the flow and the request answers with that code. Every reaction's refusals then become part of every request that can set it off. R2's "cannot happen" `ItemAlreadyRegistered` becomes a client-visible error of `/threads/reply`, and `Trashing.purge`, with ten reactions, gets a long list of impossible codes. A refusal a reaction didn't handle is a broken assumption, which is what a fault is.

```text
-- before (R2): unhandled → the request answers ItemAlreadyRegistered
then Tracking.register (item, scope: conversation)
-- after: unhandled → fault (internal error, trace id). To expose it on purpose:
then Tracking.register (item, scope: conversation)
       on ItemAlreadyRegistered: fail AlreadyTracked
```

Requests keep passing refusals through, since there the call is in plain sight on the line. Client types then list only codes someone chose.

**M3. `after` reactions need delivery and cycle rules now.**
- **Delivery.** "Not retried" is fine for a refusal or a fault. It's wrong for a crash between the commit and the `after` flow: queued mail would be lost. Record pending `after` runs in the triggering commit (an outbox), and have each `after` flow's commit mark its entry done. That's exactly once with respect to the store, which is enough, because real outside effects belong to a concept (Mailing) that does them after commit.
- **Cycles.** Section 9 rejects only cycles of `when` reactions. A loop through `after` edges, such as `notify →after→ enqueue →when→ … → notify`, is an endless chain of flows. Reject cycles that go through `after` edges too.

### Should change

**S1. Drop `answer error`.** In commons, the only write followed by an error answer is the session guard, and v4 drops that guard. A step that commits half a request's writes and then answers an error is a trap with no use left. If "record a failed sign-in" ever comes back, model it in the concept: `authenticate` succeeds with an outcome, or the attempt is recorded by an `after` reaction.

**S2. Say what `on Code: ignore` leaves bound.**

```text
role = Roling.ensureRole (...)
  on RoleExists: ignore
Roling.grant (user, role)       -- is role absent here, or is this an error?
```

Make a later use of `role` a build error unless the handler binds it, e.g. `on RoleExists: role = Roling.getRoleByName (...)`, which also means "a handler is one step".

**S3. Make `include` always name its fields: `include s (rosterName, email, section)`.** Then three rules disappear: "binds the fields the body does not bind itself", "two `include`s competing is an error", and the F2 trap where `include c` silently fills `lastActivityAt` from the wrong column. It costs a few words per use, and the reader sees where every field comes from.

**S4. Name part names in `.concept` signatures.** Calls bind by part name (`(item: post)`), and `.concept` signatures are lists of types (`flag (Reporter, Target, Reason)`). When two parts share a type (`move (Item, Item)`), there's no name to use. Default the part name to the type name in lowerCamel, and require `before: Item` where two parts would collide. Then composition calls and the concept signatures say the same thing.

**S5. Request inputs need a type the build can always find.** "Inferred from use" fails for an input that is only answered back, and it's fragile when two uses disagree. Allow `(session, limit: Count = 20)` and make an input with no inferable type an error. Identity inputs should be checked for membership while the request is decoded (as decided earlier), so a stale ID answers `NotFound`, not a fault.

**S6. Order of sibling bodies.** Name order is deterministic and survives moving reactions between files, but renaming a reaction silently changes the order. Keep it, but print the order in the flow tree and show it in the build's flow-tree diff, so a rename that reorders siblings with a warning between them is visible in review.

### Nits

- Section 11.6 says "v2"; it means v4.
- There are three ways to loop: `for each` in a head, `(for each … select …)` in an expression, and `cells : many (…)` in a view. That's acceptable, but teach them as one idea in three places.
- A one-column result is a value and a several-column result is a row, so adding a column to a query changes the meaning at every call site. The type checker catches it; say so.
- A `: (fields)` view with no row is a fault. Q5 is correct only because `readable` guards it. For views used in answers, prefer `optional`.
- `exists` and `no` are both fine; keep `no` (it reads well in `check no …`).

### Section 11

1. **Split and order:** yes. Declarative heads and views, with steps in requests and reaction bodies, is the right split. Reading all sibling heads first, then running bodies, is sound and compiles plainly:
   - each reaction compiles to `fn head(&ReadTx) -> Vec<Case>` and `fn body(&mut Flow, Case) -> Result<(), Stop>`;
   - generated action dispatch evaluates every sibling head, then runs the bodies depth first;
   - `ignore` needs a savepoint mark in the undo log.

   Teach it as "the head decides, looking at the state right after the action; then the bodies act". The v4 warnings (reads after sibling writes, stale head facts, none for siblings that only write) are the right set.
2. **Refusal defaults:** let through in requests, yes. In reactions, a fault by default (M2), not a flow failure with a client code. Listing refusals in flow trees rather than warning about them is right.
3. **`fail` vs `answer error`:** keep `fail`, drop `answer error` (S1).
4. **`after` reactions:** the right idea and a good base for the outside-world piece, with the outbox and cycle rules (M3). The trigger's own time should be bound from the trigger (`at`), as R6 does, since `now` is the later flow's instant.
5. **One `view` form:** yes. A signature header for conditions, rows, and shapes is the best unification in the draft.
6. **Completeness:** I found nothing commons does that v4 can't express. I checked the construct counts in `~/Dev/commons/src/compositions` (`where`, `each`, `whether`, `splicing`, `compute`, `is.among`, `.arranged`/`.first`/`.count`/`.distinct`, endpoint `required`/`defaults`). Each maps onto a v4 form; the session guard is dropped on purpose. What reads worse than it should: missing values in comparisons (M1), implicit `include` (S3), and what an `ignore` leaves bound (S2).

**Verdict: NOT HAPPY.** I'm close. M1–M3 are small, local changes: one comparison rule, one default, one durability and cycle rule. With those and S1–S3 I would gladly teach and build this.

## Round 2 (v7)

### GPT-6.2 Astra

V7 keeps the strongest improvement: a student can read Q7 from top to bottom and predict **Unauthorized → Forbidden → SeatNotFound → SeatNotActive** without knowing how requests compile. I would keep the syntax. Three semantic rules need tightening before I would build from it.

### Must change

1. **Narrow “at any call, a non-member is a fault.”** Taken literally, that breaks both the lookup that establishes membership and the cleanup that follows deletion:

   ```text
   p = Posting.getPost (post) otherwise PostNotFound  -- stale post must yield no row
   ```
   ```text
   when Posting.delete (post)
   then Bookmarking.clearTarget (target: post)        -- post is already gone
   ```

   State the rule in terms of the **called signature**, not the provenance of the argument. An action taking one of its *own* set members requires live membership at entry. A parameter such as `Bookmarking.Target` accepts an identity of the bound kind; it does not require that identity still to be live in Posting. An optional query probing an owned identity must be able to return no row for a non-member. For queries requiring a live member, specify that precondition separately. Otherwise Q9 can fault instead of answering `PostNotFound`, and R9 cannot perform its job. A successful membership check is evidence *at that point*, not proof across a later action and its reactions.

2. **Close the hole in “total by construction.”** V7 forbids a top-level `where` or `for each` in an exactly-one view, but `limit` and `offset` can also eliminate its one row:

   ```text
   view echo (item) : (item)
     limit 0
   ```

   Reject `limit` and `offset` wherever the current result is exactly one. Pagination on a nested `: many` field remains fine. That keeps the promise static and the explanation short.

3. **Give a failed `after` run a durable terminal state.** Recording pending work in the triggering commit fixes lost notifications. Marking it done “by its own flow’s commit” covers success, not failure: a fault rolls that flow back. Logging alone leaves a pending record for recovery to run again.

   ```text
   pending → done                     -- commit with successful store effects
   pending → failed(traceId)          -- discard effects; commit failure disposition
   ```

   Say **effects commit at most once**, not that the Rust body executes at most once. Recovery may re-execute an attempt whose outcome never committed. A recorded failure is terminal and does not block the next pending run. This needs no new `.sync` syntax.

### Answers to 1–4

1. **Round-one items:** direct-call refusal handlers, undo before recovery, used outputs on every continuing path, `none`, named wire shapes, and cycles through `after` are resolved. F3 now clearly returns `[{user: …}]`, not a list of bare IDs. The remaining cardinality and delivery holes are narrow. I support an unhandled reaction refusal becoming an internal fault rather than silently adding a public error to every triggering request.
2. **Keep `include` explicit.** In F2, `createdAt` comes from the conversation row, but `lastActivityAt` must come from *public* thread statistics. `include conversation, root, item, createdAt from c` lets a reviewer verify that distinction locally. Removing a binding elsewhere should never silently change where a field comes from. The repetition in a small projection is worth it.
3. **Yes** to `x in Concept.Set`, token-valued sessions, and kind-only decoding with `BadInput`. Q7 needs no invented seat query; Q2 can authorize before testing existence. Tokens are a Sessioning design choice, not a special request-language type. No concept refusal is needed **solely for violating an owned-member precondition**. Keep genuine domain refusals: a live seat can be inactive; a live user can lack a profile.
4. No further language forms needed. R12 demonstrates that an expired session can be ended transactionally without restoring an invisible global guard.

**Should change:** Describe the sibling-write diagnostic as one useful check, not “the one case” the compiler misses. Adding and removing the **same** set element do not commute. Also state the short-circuit narrowing that makes `no owner or watcher != owner` legal; that example teaches the missing-value rule better than the operator list.

**Nit:** Update Q7’s parity note when promoting the examples: v7 removes the missing-query qualification. Keep Q5/Q9’s formerly undefined answers separate from differences in committed writes.

**Verdict: NOT HAPPY**

### Gemini 4 Neon

### Must change

None. v7 resolves every round-1 blocker cleanly and consistently.

---

### Should change

1. **Clarify runtime membership checks vs. the build warning for parameter identities (Section 5).**
   Section 5 says *"at any call, from a request or a reaction, a non-member is a fault (decided: owned identities are checked at the call boundary)."* Spell out in one sentence that the runtime check applies only to **the called concept's own sets**—not to foreign parameter identities—otherwise readers will wonder why `R8`/`R9` (`when Posting.delete (post)` calling `Bookmarking.clearTarget (target: post)` or `Trashing.purge` on an already-deleted post) don't fault. The build warning still checks client inputs against their owning concept before *any* action (catching Q2's `Trashing.trash`), which is exactly the right split.

2. **Define the typing rule for `x in Concept.Set` (Section 3).**
   State whether `Set` must be a top-level owned set (or may also be a declared subset like `Publishing.Published`), and require `x`'s static type to match that set's identity type (so a union-typed `target` must be narrowed with `target is Posting.Post` first, keeping `is` and `in` orthogonal). Note also that `Q6` can now use `check invitation in Inviting.Invitations otherwise InvitationInvalid` instead of `Inviting.getAvailable`.

3. **Allow `constant forum = Hosting.forum ()` (or a zero-arg total-view/query alias) later if noise grates.**
   Repeating `Hosting.forum ()` at ten call sites is mildly noisy, though bearable. If you add named aliases for zero-arg `: (…)` queries, keep them distinct from compile-time literal `constant`s (or document that a `constant` initialized by a `: (…)` query is read once per flow).

---

### Nits

- **`when started` siblings:** State that multiple `when started` reactions run in name order (like sibling `when` reactions), and whether `after started` is disallowed.
- **Section 11 stale prompt:** Question 6 still says "v5" instead of "v7".
- **`optional` view with `for each`:** Faulting on a second row is fine, though worth noting in one clause that `limit 1` avoids the fault when "any/first matching row" is intended.

---

### Answers to questions 1–4

1. **Round-1 must-change items:** **All five are resolved**—and two came back better than my original suggestions:
   - *Missing values:* Rejecting `!=`, ordering, and `not` on maybe-missing values (including comparisons with a maybe-missing operand) makes Principle 4 airtight and easy to teach.
   - *Sibling write/write:* Runtime conflict detection in tests/debug builds for differing field writes on the same member—paired with static read/write warnings and flow-tree order diffs—solves determinism without the R3/R4 false alarms.
   - *Reaction refusals:* Making unhandled reaction refusals a **fault** (never a leaked answer code) is cleaner than forcing explicit handlers on already-guarded calls like R8's `TargetNotLocked` and R13's `AssignmentNotPublished`.
   - *Total `: (fields)` views:* Static totality eliminates an entire class of runtime faults.
   - *`commit error`, `on Code:` output binding, durable `after` + `after` cycle rejection:* All clean and sound.

2. **`include`: always name fields, or also allow `include from p`?**
   **Always name the fields (`include author, title from p`).** It obeys Principle 5 ("one way to write each thing"), makes every column's provenance obvious without opening `.concept` files, and prevents a newly added concept column or header field from silently capturing the wrong meaning (the exact F2 `lastActivityAt` bug). Writing four field names in `thePostSummaryOf` is a tiny, worthwhile price.

3. **`x in Concept.Set`, token sessions, `BadInput`, and dropping concept not-found refusals:**
   **All four are right.**
   - `x in Concept.Set` cleanly solves Q7 (and simplifies Q6) without polluting concepts with dummy existence queries.
   - Sessions as bearer token values match reality—an unknown/expired token is ordinary untrusted input, not a typed entity identity.
   - Checking **kind** at decode (`BadInput`) and **membership** in the body restores security/precedence parity across all 10 Commons requests (permission checks before existence checks).
   - Removing owned-identity "not found" refusals from concepts removes dead code and keeps concepts focused on domain rules—just clarify Should #1 so foreign cleanup calls remain clearly valid.

4. **Anything else before teaching and building this?**
   Nothing blocking. The split between declarative heads/views and sequential bodies, the 632 → ~261-line clarity gain on real Commons code, and the direct compilation to plain Rust all hang together unusually well.

---

### Verdict: **HAPPY**

I would gladly teach this language to students new to concept design and build the Rust compiler for it.

### Opus 5.5

## Round 2 review: composition language v7

**Verdict: NOT HAPPY**, by one item, M1. The rest of v7 I'd gladly teach. With M1, Q6 and Q7 lose their extra lookup lines, Rostering needs no new query, and the warning, with its fuzzy definition of "shown to be a member", disappears.

### Must change

**M1. An unknown identity from a client should be a refusal, not a fault.** Under v7, a client sending a stale link gets an internal error unless the request author remembered to look the identity up first. The build warns, but it has to decide what "shown to be a member" means, and section 12 still settles that case by case. The examples show the cost:
- Q6 copies `verify`'s own condition into a `check` (108 characters).
- Q7 needs a new Rostering query.
- Every concept's declared "not found" refusal can no longer be reached.

A stale link is the client's mistake, not a bug in the app, so a fault is the wrong kind of outcome.

Proposed rule: a non-member owned identity passed to an action makes the call **refuse with a generated `<Type>NotFound`**. Every action implicitly declares this refusal for each owned-identity input. The engine raises it at the call boundary, so concept code still never sees a non-member (this keeps the decided boundary check; only the kind of outcome changes). Everything else reuses rules v7 already has:
- **In a request,** it's let through on the call's own line, so permission checks written above it still come first.
- **In a reaction,** it's unhandled, so it's a fault, as v5 decided.
- **To rename it,** the author uses an ordinary handler.

```text
-- before (v7)
check exists Inviting.getAvailable (invitation, credential: temporaryPassword) otherwise InvitationInvalid
email = Inviting.verify (invitation, credential: temporaryPassword, channel: "email").address

-- after
email = Inviting.verify (invitation, credential: temporaryPassword, channel: "email").address
  on InvitationNotFound: fail InvitationInvalid
```

```text
-- Q7, no new Rostering query; an unknown seat answers SeatNotFound after the permission check
Roling.requireCapability (user, context: forum, capability: "roster:manage")
Rostering.dropSeat (seat)
```

What this gives:
- The build warning and its "shown to be a member" rules go away.
- Concepts drop their own not-found refusals, and the generated code replaces them consistently. It matches commons' names (`PostNotFound`, `SeatNotFound`).
- `x in Concept.Set` stays for requests that want the not-found answer at a point of their own choosing.

What it costs:
- Client error lists gain these codes. They're real answers, so that's honest.
- An action with its own permission refusal (`edit` refusing `NotAuthor`) answers `PostNotFound` before `NotAuthor`. The author can write `on PostNotFound: fail Forbidden` when existence must stay hidden. Commons ordered it the same way.

**Parameter identities stay unchecked.** R9 clears Formatting, Pinning, and the others with a post that `Posting.delete` just removed, so checking parameters would break cleanup. The draft should say so: only owned identities are checked at the call.

### Should change

- **S1. Session tokens need secure randomness.** Once a session is a bearer token, its token is a credential. The engine's `random` is SplitMix64, seeded by the caller: predictable, and fine for tests only. Sessioning needs a token from a cryptographically secure source, either through a separate engine call or as an input from the app boundary. This is an engine change, not a language one, but sessions as tokens are only right with it.
- **S2. Allow `constant forum = Hosting.forum ()`** for a query that takes no inputs and is never missing, read fresh in each flow. That removes ten call sites and the wrapped lines in R14 and Q10.
- **S3. `x in Rostering.Seats` makes a concept's set names part of its public interface.** I think that's right: `is Seat` asks the kind, `in Seats` asks membership, as SSF reads. Say it, so renaming a set is known to break compositions.
- **S4. Section 11 still says "v5"**, and its question 6 asks about the wrong version.

### Nits

- R3's stale-head warning is still a false alarm, which is acceptable. A later refinement: skip the warning when the two heads exclude each other on the same fact.
- The sibling field check is a fault only in tests and debug builds. Say plainly that release builds take the name order.
- Identities are sequential numbers on the wire, so clients can enumerate them. That's fine as long as no permission depends on an identity being unguessable; teach that.

### Answers

**1. Are my round-1 must-change items resolved?** Yes, all three.
- **M1 (missing values):** resolved. Treating a comparison with a maybe-missing operand as maybe-missing also closes the `not (a = b)` gap, and `none` and `exists` on lists make it complete.
- **M2 (refusals in reactions):** resolved. An unhandled refusal is a fault, never an answer code. Handlers catch only their own call's refusal, and `ignore` can't leave an output that is used later unbound.
- **M3 (`after`):** resolved. Runs are recorded in the triggering commit, run once with respect to the store, cycles through `after` are errors, and failures never reach the request.

`commit error` now has a real use (ending an expired session and answering `Unauthorized`), so I withdraw my request to drop it. The name says what it does.

**2. `include`: keep naming the fields always.** An implicit `include from p` brings back the F2 trap. If the author forgets to bind `lastActivity` explicitly, it silently comes from the row's column of the same name, which means something else (all activity, not public activity). Repeating the header is a few words and shows the reader exactly where each field comes from. If repetition really grates, the only safe shortcut is `include p` when every header field is a column of `p`, and that's rare enough to skip.

**3. The four questions in turn:**
- **`x in Concept.Set`:** right (see S3), and less often needed under M1.
- **Sessions as token values:** right. A session is something a client holds, and expiry reading as none keeps every request's first line honest. It needs S1.
- **`BadInput` for a wrong-kind identity:** right. It's a client bug, caught when the request is decoded, and it reveals nothing.
- **"Concepts need no not-found refusals for their own identities":** right in spirit. M1 makes it true without making the answer a fault: the refusal is generated, not removed.

**4. Anything else that must change:** only M1. Under it, the "client identity without a lookup" warning should be dropped, not kept alongside.

## Round 3 (v8)

### Gemini 4 Neon

### Round-2 items

All of my round-2 items are resolved—and the v8 boundary rule is cleaner than v7's:

- **Owned vs. parameter identities (R2 Should #1):** Generating `<Type>NotFound` refusals for owned-set action inputs while checking foreign parameters for kind only is a great synthesis. Concept code still never sees a non-member, reactions still fault on unhandled `<Type>NotFound`, post-delete cleanup (`R8`/`R9`) stays clearly valid, and `Q7` drops its extra lookup line. (In `Q6`, `Inviting.verify` can now drop its lookup line too and map `on InvitationNotFound: fail InvitationInvalid` if you want to keep unknown invitations indistinguishable from bad credentials.)
- **`x in Concept.Set` typing (R2 Should #2):** Scoped to top-level owned sets with matching member type, orthogonal to `is`.
- **Short alias for zero-arg queries (R2 Should #3):** Settled cleanly via a one-line `view` (`view theForum () : (forum)`), keeping `constant` pure.
- **Nits:** `when started` sibling ordering, `no after started`, `limit 1` on `optional` views, and section 11's "v8" label are all fixed.

The other v8 additions—left-to-right narrowing on `and`/`or`, committed `done`/`failed` states for `after` runs, banning `limit`/`offset` on `: (fields)` views, secure random tokens, and add/remove conflict checking in tests—all tighten the spec without adding complexity.

---

### Must change

None.

### Nit

- **Section 5 duplicate sentence:** *"A session is a value (a token), not an identity: an unknown or expired token reads as none in `signedInUser (session) otherwise NotSignedIn`."* is repeated right after the `tx.random()` sentence—delete the second copy.

---

### Verdict: **HAPPY**

Ready to freeze, teach, and build.

### GPT-6.2 Astra

All three round-2 blockers are resolved. I would teach and build v8.

1. **Membership follows the called signature.** `Posting.delete(post)` can refuse `PostNotFound`; `Bookmarking.clearTarget(target: post)` can still clean up after that deletion because its parameter requires the right kind, not a live post. An optional lookup of the deleted post finds nothing; an exactly-one query faults rather than inventing a row.
2. **Exactly-one views keep their cardinality.** Neither `limit 0` nor `offset 1` can erase the promised row. Pagination remains available inside a nested `many` field.
3. **`after` has a durable outcome.** Successful writes commit with `done`; `failed(traceId)` records failure without those writes. Recovery may repeat an attempt whose outcome never committed, not its committed effects. The draft correctly limits that guarantee to the store, not email delivery.

**No must-change items.** One detail when updating the examples: Q7 can simply drop its lookup, because `SeatNotFound` is already the intended public answer. Q6 can drop its lookup **if it maps the generated refusal**, so an unknown invitation and a wrong credential still give the same answer:

```text
email = Inviting.verify (invitation, credential: temporaryPassword, channel: "email").address
  on InvitationNotFound: fail InvitationInvalid
```

That contrast is worth teaching: let the generated refusal through when it says what the client should learn; map it at the call when it would reveal too much.

**Verdict: HAPPY**

### Opus 5.5

## Round 3: composition language v8

**Verdict: NOT HAPPY**, on one small item, M1 below. With it, I'd gladly teach and build this, apart from the nits.

### My round-2 items

- **M1 (an unknown client identity should be a refusal, not a fault): resolved.** An action that takes a member of its own concept's sets refuses with a generated `<Type>NotFound`. Parameters are checked for kind only, and the warning is gone. Q6 and Q7 can drop their lookup lines.
- **S1 (secure session tokens): resolved.** Tokens come from a secure random source, separate from the replayable `random`.
- **S2 (a constant for `Hosting.forum ()`): handled another way.** The draft gives the query a short name through a view instead of allowing a constant. I can accept that.
- **S3 (set names become interface): resolved.** It's stated, along with the matching-type rule for `x in Concept.Set`.
- **S4 (section 11 version): resolved.**
- **Nits: resolved.** Release builds use name order, guessable identities are stated, and the sibling check now covers adding and removing the same member.

The other changes are sound:
- `after` runs end **done** or **failed**, committed.
- `and`/`or` narrow left to right, so `no owner or watcher != owner` checks cleanly.
- `limit 1` is allowed only in `optional` views.

### Must change

**M1. A `: (…)` query on a client's stale identity is still a fault.** v8 says a query given a non-member "is a fault (a `: (…)` query, which promises a row)". That is the round-2 problem again, moved from actions to queries. "Get by id" queries that promise one row are natural concept design (round 16's `flagDetails (Flag) : (Target, Stage)` was one). Section 3 also lets a `: (…)` call be an argument because it's "never missing", which it no longer is when its input comes from a client:

```text
request renameThread (session, conversation: Conversing.Conversation, title)
  user = signedInUser (session) otherwise NotSignedIn
  check Conversing.details (conversation).owner = user otherwise Forbidden
  -- details : (owner, title). A stale id from the client gives an internal error.
```

The fix is to apply the action rule to queries too:

> At a call from a request's flow (its steps, its views, the `when` reactions it sets off), an owned-identity input that is not a member gives `<Type>NotFound`. For an action, that's its refusal. For a `: (…)` query, the request fails with that code at that line. For an `optional` or `many` query, the query finds nothing. In a reaction, as now, an unhandled `NotFound` is a fault.

Because the code appears at the line where the query is called, a check written above that line still runs first.

There's a wording question here. A `: (…)` query in a reaction head, given a stale identity from a sibling's deletion, could leave the case out or be a fault. A fault is right, since the head reads right after the triggering action and saw a member. Say so in the same paragraph.

### Nits

- In section 5, the old sentence "A session is a value (a token), not an identity: an unknown or expired token reads as none …" now follows its replacement. Delete the duplicate.
- Section 3's "a call that is never missing, such as … a `: (…)` query, may be an argument" should add "(it can answer `<Type>NotFound` in a request)", or point to the M1 rule.

## Round 4 (v9, confirmation)

### Opus 5.5

**M1 is resolved.** The section 3 note and the duplicate-sentence nit are fixed too.

**One wording fix is still needed in section 5.** The parenthetical says the request fails "in its steps, its views, and the `when` reactions it sets off". The next clause then says that in a reaction, head or body, it's a fault. Those two contradict each other for the reactions a request sets off. My round-3 wording had the same slip.

The fault reading is the right one, and it matches actions, where an unhandled refusal in a reaction is a fault. So the parenthetical should read: "(in its steps and the views they call)".

**Verdict: HAPPY**, with that phrase fixed.

### GPT-6.2 Astra

**Still HAPPY with the change.** Section 5 needs one correction: remove “and the `when` reactions it sets off,” which contradicts the next clause. State the rule by caller: an exactly-one query given a non-member fails a request with `<Type>NotFound`; in a reaction head or body, it faults. A view inherits its caller’s context. That keeps reaction faults out of the request’s public error codes.

### Gemini 4 Neon

**Still HAPPY, with one contradiction in the new sentence to fix:**

The parenthetical says *"fails the request with `<Type>NotFound` at that line (in its steps, its views, **and the `when` reactions it sets off**)"*, which directly contradicts the next clause (*"**in a reaction (head or body) it is a fault**"*).

Drop *"and the `when` reactions it sets off"*:
- In a request (its steps and the views it calls): `<Type>NotFound` (consistent with actions, and permission checks above the line still run first).
- In any reaction (head or body): a **fault** (consistent with unhandled action refusals in reactions).

With that wording fix: **Verdict: HAPPY**.

## Round 5 (v10)

### GPT-6.2 Astra

The `when` / `where` / `then` split is an improvement. R11 shows why: the conversation is found in `where`, before a sibling can delete its node; `then` uses that captured identity. The layout now explains *when the read happens*, not just where to indent it. And once `=` only introduces a name, `if node = …` no longer needs `let` to distinguish it from a comparison.

### Must change

**Distinguish a missing argument to a required part from `none` passed to an optional part.** Section 3 currently says both “a call whose argument is missing finds nothing” and that a missing value may be passed to an optional part. Those give different answers for a perfectly useful read:

```text
bySection = Rostering.students(section: none)
```

If `section` is optional and the query returns students without a section, it must actually receive `none`. Specify the rule by the **callee’s part**:

- Optional part: pass the missing value and run the call.
- Required part, in a declarative read: if the argument is missing, skip the call and find nothing (no row, or an empty list for `many`). Even an ordinarily exactly-one result can then be missing; account for that when checking total views.
- Required part, in a step: require a present value before calling. Naming it with `otherwise none` does not make it present.

That preserves R4: if `getItem` finds nothing, `getPost(post: …)` is not called. It also distinguishes absence from a *present but stale identity*, for which the generated not-found rule still applies.

### Both open points

**Keep view conditions bare.** Teach one rule for reactions and views: “A line that does not name or enumerate anything must be true for the case to survive.” Thus `intact(c.item)` filters; `locked = Locking.isLocked(…)` returns a field and keeps a row even when `locked` is false. Marking just the filter in views gives students two spellings for the same facts. Instead, require a boolean condition and give a specific diagnostic for a bare row-valued call: “Did you mean `exists …` or `p = …`?” Never discard a result as an effect in a view.

**Choose (d): `each` for cases and list expressions; `for each` only for a step block.**

```text
where each review in Reviewing.pinned(item)
replies = count(each p in posts where exists Conversing.parent(p.node))

for each review in Reviewing.pinned(item)
  Reviewing.unpin(review)
```

Now “`for each` opens an indented block” has **no exception**. Students can tell whether they are describing rows or running steps without counting indentation or remembering that `count(for each …)` is special. Inline `each` ends at the closing parenthesis; its variable does not escape.

### Should change

- Make the teaching examples pass the proposed checker. In `homeFeed`, `post : (…)` promises one row but binds an optional `Posting.post` inside it; also `c.item` supplies a part named `item`, not `post`. If the feed should omit a missing post, write `p = Posting.post(post: c.item)` **outside** the nested field, then `include author, content, createdAt from p` inside. That demonstrates the exact difference between omitting the feed row and returning `"post": null`.
- Keep `reads` as specified. Its generated reader should use the caller’s flow snapshot, and the flow tree should conservatively include the possible generated not-found codes from its available queries. A code-backed view must not become a way to hide dependencies or turn a failed required query into a successful read.
- Q6 needs a handler on an action followed by a projection; it does not need two actions nested on one line. Require a unique action call on a step with `on`, or ask the author to split the step. Then handler attachment stays obvious.

I see no need for another composition form. The blocker is the missing-argument contract, not the section syntax or Commons coverage.

**Verdict: NOT HAPPY**

### Gemini 4 Neon

v10 is a real improvement over v9: the `when` / `where` / `then` layout, `=` vs `is` / `is a`, `<Part>NotFound`, and code-backed `reads` views all read cleanly and hang together. One semantic trap and one self-contradiction in the draft still need fixing before freezing.

---

### Must change

#### 1. Make `include ... from <lookup>` follow the same missing rule as `=`
Today, binding `p = lookup` then `include a, b from p` **drops** the case when `lookup` finds nothing, while inlining `include a, b from lookup` **keeps** the case with all-`null` fields (F1 vs F2). Refactoring a temporary variable in or out silently flips "drop row" into "emit all-null row"—a classic student trap, and inconsistent with `otherwise none` everywhere else.

Make `include ... from <lookup>` drop the case when `lookup` finds nothing, and require `otherwise none` to keep it with missing fields (while `include a, b from g` on an already-`otherwise none` variable still keeps missing fields):

```text
-- Before (v10): F1 omits `otherwise none` yet keeps missing grades; F2 needs dummy `p` to drop missing posts
include grade, score, status from Grading.getGrade(learner, item)      -- keeps nulls!
p = Posting.getPost(post: item)
include author, content, createdAt, editedAt from p                    -- drops row!

-- After: one rule matching `=`
include grade, score, status from Grading.getGrade(learner, item) otherwise none  -- keeps nulls
include author, content, createdAt, editedAt from Posting.getPost(post: item)     -- drops row
```

#### 2. Fix the self-contradictory `homeFeed` example in Section 7
Section 7 states *"A nested `: (fields)` field must be total, like a `: (fields)` view"*, yet the `homeFeed` example directly above it puts an optional lookup (`p = Posting.post(c.item)`) inside a non-optional `post : (author, content, createdAt)` nested field. Either make it `optional` (giving `null`) or lift the lookup to the outer body (dropping the feed row):

```text
-- Before (v10): violates Section 7's own totality rule
post : (author, content, createdAt)
  p = Posting.post(c.item)
  include author, content, createdAt from p

-- After (to drop the feed row when missing, matching F2):
p = Posting.post(c.item)
post : (author, content, createdAt)
  include author, content, createdAt from p
```

---

### Should change

1. **Inline list expressions should use `each`, not `for each`** (see Open Point 2 below): `count(each p in posts where ...)` removes the contradiction with Section 6's rule that `for each` always opens a block.
2. **Nit in Section 8 spacing:** `view theForum () : (forum)` / `forum = Hosting.forum ()` still has spaces before `()`, contradicting Principle 5 (`view theForum() : (forum)` / `forum = Hosting.forum()`).

---

### Open points

1. **Bare condition lines in view bodies (`intact(c.item)`): keep them bare.**
   Once reactions have a `where` section containing names, `each`, and bare conditions, *"a view body is a `where` section without the keyword"* is one simple rule. Reintroducing `where` as a per-line prefix inside views would give `where` two different syntactic roles (section header vs. condition prefix) and break that symmetry. Teach students on day one that views never act—every line is a fact—and encourage predicate-style view names (`isIntact`, `mayModerate`) so bare calls obviously read as conditions.

2. **`each` vs `for each`: option (d) — `each` for all declarative cases/lists, `for each` strictly for step loops.**
   - **`each`** (never opens a block): `where` sections (`each watcher in ...`), view bodies (`each post in ...`), **and** inline list expressions (`count(each p in posts where exists Conversing.parent(p.node))`, `max(each p in posts select p.createdAt)`).
   - **`for each`** (always opens an indented block): imperative loops in `request` and `then` steps only.

   This beats (b) because using `each` for both flat clauses and indented blocks brings back the exact scope confusion the lead designer just fixed, and it beats (a) by removing v10's lone exception where `for each` appears without a block inside `count(...)`. Students get one zero-exception rule: **`each` describes items; `for each` loops over a block.**

---

### Verdict: **NOT HAPPY** (tiny gap—fix Must #1 and #2 and I am enthusiastically **HAPPY**)

### Opus 5.5

## Round 5 review: composition language v10

**Verdict: HAPPY.** Nothing must change. The new layout (`when` / `where` / `then`, `is` / `is not` / `is a`, `if post = …`) fixes the two student complaints, and nothing in the 32 examples or the commons sweep shows a regression in meaning. I'd gladly teach and build this, with S1 and S2 below as the two edits I care about.

### What reads better in v10

- **One place decides whether a reaction applies.** A reader looks for the `where` section and finds everything there.
- **`is` reads as English:** `t.assignee is user and t.state is Open`.
- **`=` only names a value.** That removes the last hint of v4's implicit equality.

### Should change

**S1. Inline lists should use `each`, not `for each`** (see open point 2 below):

```text
-- before
replyCount = count(for each p in posts where exists Conversing.parentOf(node: p.node))
-- after
replyCount = count(each p in posts where exists Conversing.parentOf(node: p.node))
lastActivityAt = max(each p in posts select p.createdAt) otherwise none
```

**S2. Pin down how a view written in code returns a generated `NotFound`.** "A generated `NotFound` inside it follows its caller's context" is the right meaning. But code can't fail a request without returning something, and round 16's made-up values must not come back. State the generated shape now, even though building it waits:

```text
fn relay_legs(&self, reads: RelayLegsReads<'_>, relay: Relay) -> Result<Vec<RelayLegsRow>, NotFound>;
// a `: (…)` query on the handle returns Result<Row, NotFound>; the code uses `?`.
// optional and many queries return Option / Vec, as in views.
```

The caller then turns `NotFound` into the request's code, or into a fault in a reaction, exactly as for a written view.

**S3. The forum's identity.** The examples confirm that the `theForum()` view is no shorter than `Hosting.forum()` (ten call sites). Allow `constant forum = Hosting.forum()`, limited to `: (…)` queries with no inputs and read fresh in each flow. If that's still declined, drop the view suggestion from section 8; it doesn't help.

### Nits

- **Codes named after the part.** Within one concept, a post passed as `post` gives `PostNotFound` and as `target` gives `TargetNotFound`. That's acceptable, since naming the part is the point, but the generated client error list should show each code's type so clients can group them.
- **R6's rule.** "Only facts that decide go in `where`" (R6 moved its rendering into `then`) should be stated as style, not as a build rule. The build can't tell a deciding computation from one that doesn't decide, and an author may name a computed value that a condition then uses.
- **`where` has a second job** as the guard in `if … where` and `for each … where`. It means the same thing there (keep the cases where it holds), so keep it, and give it one sentence in section 6.

### Open point 1: bare condition lines in view bodies

**Keep them bare.**
- In a reaction's `where` block, conditions are already bare lines (`kind is Staff`, `not Roling.holdsRoleNamed(...)`). A marker only in views would give one idea two spellings.
- A view body is a `where` section by definition, and the build rejects an action call there, so a bare call can only be a query or view used as a fact.
- What actually misleads is the name, not the missing keyword. `intact(c.item)` reads like a function call; `isIntact(c.item)`, `mayModerate(user)`, and `hasChildren(node)` read as facts.

Teach "in a `where` section and in a view body, every line is a fact." Add a naming guideline that condition views and boolean queries read as predicates (`is…`, `has…`, `may…`), and have the build hint when a condition view's name doesn't. Renaming commons' `intact` to `isIntact` is a one-word change.

### Open point 2: `each` and `for each`

**Option (d): `each` wherever something describes a set, `for each` only where steps run.**

- **`each`** goes in `where` sections, in view bodies, and in list expressions: `count(each p in posts where …)`, `max(each p in posts select p.createdAt)`. All three describe a set of cases or rows, and none of them acts.
- **`for each`** goes only in steps (request bodies and `then`), where it opens a block of actions that runs once per row.

That gives one rule a student can state: "**each** describes, **for each** does." The visible difference earns its place because the meanings really differ. A `where` line multiplies the cases, while a step loop repeats actions in order, writes state, and can fail midway.

The other options:
- **(b), one word everywhere,** hides that difference in exactly the place where order and failure matter.
- **(c), `for each` everywhere,** is v9's form, which the lead designer already found confusing in declarative sections.
- **(a), as v10 stands,** is right apart from list expressions. They're declarative, yet use the loop word; S1 fixes that.

## Round 6 (v11, confirmation)

### Gemini 4 Neon

### Round-5 items

Every round-5 item is resolved cleanly:

- **`include … from <lookup>` (Must #1):** Now follows `=` exactly—bare drops the case when nothing is found, `otherwise none` keeps it with missing fields, and including from a maybe-missing name or optional column gives missing fields. No more silent semantic flips when refactoring a temporary variable.
- **`homeFeed` example (Must #2):** Lifting `p = Posting.post(post: c.item)` to the outer body makes the nested `post : (author, content, createdAt)` field genuinely total.
- **`each` vs. `for each` (Should #1):** One zero-exception rule—`each` describes items in `where`, views, and list expressions; `for each` loops over a block in steps.
- **Section 8 spacing nit (Should #2):** Gone.

The remaining v11 refinements—missing arguments following optional vs. required parts, helpful hints on bare row-valued calls in views, `Result<…, NotFound>` for code-backed views, and one-action-per-handled-step—all tighten the spec without adding complexity.

### Must change

None.

### Verdict: **HAPPY**

Clean, cohesive, teachable, and ready to build.

### Opus 5.5

**Verdict: HAPPY.** Nothing must still change. One wording nit below.

**My round-5 items:**
- **S1 (`each` in list expressions): resolved.** `each` now describes and `for each` only loops over a block in steps, and the `threadStats` example uses `each`.
- **S2 (generated `NotFound` from a view written in code): resolved.** A `: (…)` query on the handle returns `Result<Row, NotFound>`, the function returns `Result<…, NotFound>`, the caller maps it by context, and the flow tree lists its codes.
- **S3 (the forum's identity): resolved by my fallback.** The suggestion of a view for a query with no inputs is gone. I'd still welcome a constant for such a query later, but it's not blocking.
- **Nits: resolved.** Codes are shown with their types, "only what decides goes in `where`" is stated as style, and `where` as a guard is explained.

**The new rules hold together:**
- A missing argument now depends on the called part. That's the right split: an optional part receives `none`, and a required part skips the call in declarative sections and must be bound first in steps.
- `include … from <lookup>` now leaves the case out, the same as `=`.
- The hint for a bare call that returns a row, plus predicate names, covers the view-condition concern.
- One action per step under a handler removes the question of which call a handler belongs to.

**The wording nit:** a `: (…)` query whose required argument may be missing is skipped in a declarative section, so it may find nothing. Section 3 should add "so the build treats it as a lookup". Otherwise a total `: (fields)` view could contain one without `otherwise none`, and a `not` in front of it is rejected as maybe-missing.

### GPT-6.2 Astra

Yes. V11 resolves my round-5 items. `Rostering.students(section: none)` runs when `section` is optional. If a required argument is missing, a declarative read skips the call; a step must first establish a present value. That distinguishes absence from a stale identity, which reaches the call and follows its membership rule.

The syntax now has a reliable scope cue: `each` describes rows; `for each` opens a step block. Bare view predicates remain filters, not actions. In `homeFeed`, the outer lookup drops a feed item with no post, and the nested field shapes a post already found.

A handler attaches to exactly one action call. A code-backed view reads on its caller’s flow, propagates `NotFound` in the caller’s context, and exposes its possible codes in the flow tree.

Nothing must still change.

**Verdict: HAPPY**

## Round 7 (triage after the weirdness checks)

### GPT-6.2 Astra

1. **Must — make nullable view fields explicit.** `optional post` should mean that a missing direct lookup keeps the row with `post: null`. For `include` from a missing lookup, keep the row only if *all* selected fields are optional. This does not protect against an intermediate binding dropping a case: an inbox fixture with a deleted target is still necessary. I would not require `otherwise skip` on every join.

2. **Must — require projection of multi-column action outputs.** Naming the result and using `linked.seat` is fine; returning `linked` whole lets an output added for a reaction silently change a client response. This rule does not catch returning the *input* instead of the output.

3. **Drop blanket `NotFound` suppression; keep narrowing and diagnostics.** `exists someView(x)` must not swallow a generated `NotFound` from an unrelated lookup *inside* the view, especially in a permission check using `no`. Use `x in Concept.Set and …` for an intentional membership probe. Point to the exact failing call for other conditions. `exists hasChildren(node)` tests presence, not whether the node has children: a present `false` exists.

4. **Must — settle timing and ordering.** Snapshot the loop list at entry; evaluate its guard when each row is reached, equivalently to an `if` inside the loop. `fail` aborts startup or marks an `after` run failed; neither answers a client. Sort and slice the completed rows of the body containing the trailer, including nested bodies.

5. **Keep — separate request names.** Requests cannot be called from expressions; rejecting `grant = Roling.grant(…)` because an endpoint is named `grant` buys nothing.

6. **Drop implicit field union.** `email` in one branch and `emial` in another should be an error, not two nullable fields. Allow explicit `email: none` to acquire its type from the matching answer field in another branch. Decide whether returning `null` rather than omitting the key is acceptable for that endpoint.

7. **Keep — destructure a lookup with `otherwise`.** Select columns by name; the fallback handles an absent *row*, not a present row with a nullable column.

8. **Keep — allow an unlabelled argument for exactly one part.** `isReadable(question)` is unambiguous. If a second part is added, recheck the call by the ordinary named-part rules.

9. **Keep — allow `user as target`.** Frequency understates the risk. Single binding catches binding `user` twice; it does **not** catch `check mayManageRoster(user)` authorizing the supplied target instead of the signed-in actor.

10. **Drop — no `include all`.** A header lists what leaves the application; explicit projection says where it came from. Keep both, especially for rows assembled from multiple sources.

**Missed:** Correct Q7 to return `dropped.seat` from `Rostering.dropSeat(seat)`, not the input ID. Test the changed seat record on the wire. Also specify that a required request key must exist *before* its value codec runs, while a present JSON `null` can reach a nullable codec. Otherwise WriteStudentNote cannot distinguish omission from an explicit null.

**Readiness:** High confidence the composition language is ready to implement Commons; moderate confidence in client parity until tested. The remaining decisions are real: role contexts and course keys need a migration choice, and task lists should store member identities rather than assume a computation can reconstruct them from text. The likeliest failures are plausible successful answers with the wrong shape or missing rows. Start with wire fixtures for DropSeat, an ungraded cell, and an inbox notification without presentation; pair those with authorization fixtures where caller and target differ.

**Verdict: HAPPY**

### Gemini 4 Neon

### 1. Triage of 1–10

1. **`optional` on view header fields — `must`.** Prevents silent row-dropping (C2, C3, C4, F1) and resolves Adversarial #3 (`parent = t.parent` vs `include parent from t`) with zero new syntax; disallow redundant `otherwise none` on direct `optional` header-field bindings so there is one way.
2. **Forbid answering/passing a multi-column action output whole — `must`.** Closes a silent wire-shape bug (C9, C13) whenever an action adds columns for reactions.
3. **`exists`/`no` + `in` narrowing + hint — `must`, with one disagreement.** Keep `x in Concept.Set` narrowing `and`/`or` and the condition hint for generated `NotFound`. **Disagree** on making `exists`/`no` swallow `NotFound` on `: (…)` queries: `exists Conversing.hasChildren(node)` would compile and return `true` for a present `false` (Adversarial #2). Instead, reject `exists`/`no` on `: (…)` queries with a diagnostic pointing to `x in Concept.Set`; `optional`/`many` queries already never raise `NotFound`.
4. **State the surprising rules — `must`, with one disagreement.** Agree on `order by`/`limit`/`offset` as view-body trailers (fixing `gradebook`) and specifying `fail` in `after`/startup (better: disallow `fail Code` where there is no client, or mark the run failed). **Disagree** on `for each … where` running per iteration: filter the list **once at entry** (matching `each x in list where …` and "the list is read once"), and put live re-checks in an inner `if` (Adversarial #9).
5. **Separate namespace for requests — `keep`.** Zero syntax, removes pointless clashes (`grant`, `latest`, `balance`).
6. **Unify request answers differing only by missing fields — `keep`, with a guardrail.** Fixes C1 cleanly, but require one answer's field set to be a **subset** of the other's (or nested row fields) so a misspelled field name (`profiel` vs `profile`) doesn't silently unify into two nullable fields.
7. **Destructuring lookups with `otherwise` — `keep`.** Matches action outputs, cuts C7/C8/C10 boilerplate at zero syntax cost; also state `answer <optional query>` is disallowed (bind with `otherwise`).
8. **Omit label on one-part calls — `keep`.** Removes ~22 noisy labels across 19 compositions with zero ambiguity.
9. **`user as target` input rename — `drop`.** "Bound once" already catches the habitual `user = activeUser(session)` slip on line 1; not worth new syntax for ~3 endpoints.
10. **`include all from t` — `drop`.** Reopens silent column-capture bugs when schemas change.

---

### 2. Missed items from the two reports that must change

- **Grammatical continuation, not line-prefix (Adversarial #12; Ergonomics #15):** `on` and `otherwise` should continue only when forming an `on Code:` handler or `otherwise` suffix (so `on = c.createdAt` stays a valid binding); distinguish `answer = expr` from `answer (fields)`; allow `at "/..."` to continue a request header.
- **Remove Section 5's self-contradiction on `<Part>NotFound` (Adversarial #10):** Delete *"Concepts do not declare their own 'not found' refusals for their own identities"* (which contradicts *"A concept may also refuse a member with that same code on purpose"*) and state that one `on NotificationNotFound:` catches both origins.
- **Include `not (x in list)` in Section 3's maybe-missing rule (Adversarial #7):** State explicitly that `not (x in targets)` is rejected when `x` may be missing.
- **Tooling note (Adversarial #6):** Warn when a maybe-missing argument implicitly skips a required-part call returning a list (catches sectionless students silently getting no assignments).

---

### 3. Readiness

**Ready to build all of Commons** (high confidence). Testing 51 hard/representative compositions plus the 371-composition sweep turned up no expressiveness blockers—only edge-case semantics that this round closes.

**Most likely failure modes during implementation:**
1. **Wire-shape mismatches** during migration (`{ seat: id }` vs `{ seat: { … } }`, `[{"user": …}]` vs `[user]`, required-nullable JSON `null` vs omitted keys in Adversarial #11/#14)—mitigate with golden JSON fixtures from Commons.
2. **Silent behavior drift from concept signature changes** (`optional` ↔ required parts or queries in Adversarial #2/#6)—mitigate with the compiler diagnostics and flow-tree diffs.
3. **Concept-layer scope** (`Hosting`, string→classification updates, open-context `/roles/grant`) taking more churn than the `.sync` compiler itself.

---

### 4. Verdict: **HAPPY**

Apply the `must` fixes (including the #3/#4 refinements and the Section 2/5 cleanups), freeze v12, and build.

### Opus 5.5

## Round 7: what to change after the weirdness checks

**Verdict: HAPPY,** provided items 1–4 and M-a below land. All of them are rules or wording; none adds syntax.

### 1. Per item

| # | Call | Reason |
|---|---|---|
| 1 | **Must** | Today, forgetting `otherwise none` silently drops rows. Putting `optional` in the header moves that choice to where the client's type is decided, and the build can enforce it. Keep `otherwise none` for steps and for names that aren't header fields. |
| 2 | **Must** | Answering a whole several-column action output compiles and answers a plausible but nested shape. Actions gain columns all the time, so this would recur. |
| 3 | **Must** | `exists`/`no` are questions by intent, so they should never fail a request. `in Concept.Set` narrowing the right side of `and` (like `exists` and `is a`) gives the fix for the remaining `: (…)` cases, and the hint makes the hidden exit visible. Keep the v9 order everywhere else: the generated `NotFound` comes before `otherwise`. |
| 4 | **Must** | These are rules already in force but unstated. Also correct the gradebook example, which puts `order by` among the facts, and add the adversarial report's matrix of `is not`, `not (…)`, and `not` of a condition view. |
| 5 | **Keep** | Requests and variables are different things, so separate namespaces cost nothing. |
| 6 | **Keep** | Unifying answers that differ only by missing fields follows directly from item 1, and the client type is honest (`T \| null`). |
| 7 | **Keep** | Taking a row apart with `otherwise` combines two existing rules, so there's nothing new to learn. |
| 8 | **Keep** | Omitting the label on a one-part call is a rule, not syntax. If the concept later adds a part, every call site fails to compile, so the change is loud, never silent. |
| 9 | **Keep (I disagree with the triage)** | `user as target` prevents a silent **permission** mistake. In `linkUser` or `grantRole`, writing `check mayManageRoster(user)` out of habit checks the target, not the caller. That's an authorization bug in about five commons requests, and exactly the kind of silent wrong answer this round's lens says a change must prevent. `as` already means "a second name" in the application file, so it adds no new word. |
| 10 | **Drop** | `include all` reopens the implicit-fill trap. Repeating a few field names is clearer. |

### 2. Missed items that must change

**M-a. The line-continuation rule needs to be a grammar rule.** Today any line starting with `otherwise` or `on` continues the previous line, so `on = c.createdAt` is ambiguous. A real parser needs a firm rule:

```text
-- continuation only for a grammatical suffix of the previous step:
--   otherwise <Code | none>      on <Code>: <step>
on = c.createdAt          -- a naming line
  on NotFound: fail Gone  -- a handler
```

In the same way, tell `answer = …` (a naming line) apart from `answer (…)` (an ending) by form, not by position.

### Should change

- **A skipped call that returns a list.** In a declarative section, a maybe-missing argument to a required part skips the call. For a `many` call, that yields an empty list, so the cases disappear silently. The adversarial report's example: a student with no section gets no assignments that were published to everyone. Have the build hint when a maybe-missing argument skips a `many` call. It is the same class of silent drop as item 1.
- **One code from two sources.** Remove the absolute sentence "concepts do not declare their own not-found refusals", which contradicts "a concept may refuse with that code to hide a member". Have the build check that a concept's declared `<X>NotFound` matches the generated name.
- **Nullable vs. omittable inputs.** `optional note` accepts both a missing key and `null`. Say how a required input whose value may be `null` is written, or record it as an input shape the language doesn't have yet.
- **The adversarial report's tooling items.** A flow tree that shows the two phases (decide, then act), warnings that name the sibling, the write, and the read, and teaching that `after` reads fresh state. Put these in the first build, not later.

### 3. Readiness

Yes. With items 1–9 and M-a, plus the concept changes in `concept-changes-before-after.md`, the language can express all of commons.

**Confidence: high on what the language can express (about 90%).** Two sweeps covered 371 compositions, plus the 19 oddest cases, and nothing was blocked. **Medium on getting a faithful port the first time.**

What would most likely go wrong is the port, not the language:
- **Wire shapes.** Q7 answers the seat's identity where commons answered the seat's row. `present : many (user)` and a bare one-column query look the same in source but answer different shapes.
- **Concept-change choices.** Typed identities versus value keys for course data are each client-visible.
- **Purge cascades.** Their behaviour depends on the order of siblings and on whether a read sits in `where` or `then`.

Mitigation:
- Record commons' answers for every endpoint and compare the port's output against them field by field, not just its types.
- Make the adversarial report's mutations regression tests: purge of a reply-less root post, an ungraded cell, a student with no section, a self-answered question.

## Round 8 (v12, final confirmation)

### GPT-6.2 Astra

No further language change is needed. Correct two sentences before using v12 as the implementation reference:

- **§3:** Say “a several-column **action** result cannot be answered or passed whole.” The unqualified wording conflicts with §5, which permits `answer <view or query call>`. The safeguard is for actions that gain output columns for reactions; query and view rows remain valid responses.
- **§7:** An exactly-one view must forbid lookups **that can drop its row**, not every lookup lacking `otherwise none`. In `threadStats`, an empty `max(…)` correctly gives `lastActivity: null` because the header declares `optional lastActivity`. The view still returns exactly one row.

Both are wording corrections with clear checker tests. Snapshotting a loop’s guard at entry is consistent, and the explicit inner `if` covers live checks. The required-but-nullable input remains a documented wire-compatibility gap, not a reason to reopen the composition language.

**Verdict: HAPPY**

### Opus 5.5

**Verdict: HAPPY.** One sentence must still change. Everything else from round 7 landed as agreed, and I accept your smaller choices on #3, #4, #6 and #9.

**Must change (wording):** section 7's rule for total views contradicts v12's own example. The rule says a `: (fields)` view's top level may not use "a lookup (including `min`, `max`, `first`) without `otherwise none`". But `threadStats` is a `: (…)` view, and it now fills `optional lastActivity` with a bare `max(…)`. That's correct under the new header rule, and it breaks the sentence. Reword it: the top level may not use a lookup without `otherwise none` **unless it fills only `optional` header fields**.

**Nits:**
- The hint for a bare call that returns a row suggests "`exists …`". Since `exists` is now rejected on `: (…)` queries, it should suggest "`exists …`, `x in Concept.Set`, or `p = …`".
- Section 7's prose example `cells : many (item, score, status)` should mark `score` and `status` `optional`, to match the gradebook example.

### Gemini 4 Neon

Nothing design-level must change—v12 is tight, consistent, and ready to freeze. Two tiny prose contradictions slipped in during the v12 edits and are worth fixing in place before locking the doc:

1. **Section 3 ("Results"):** *"A several-column **result** can be named, but not answered or passed whole"* is accidentally broader than intended and contradicts answering a query's row (`answer (balance: Banking.getBalance(learner))` and Section 3's own *"a field bound to a several-column query answers rows"*). Change **"result"** to **"action output"**.
2. **Section 7 (": `(fields)` view is total"):** *"or a lookup (including `min`, `max`, `first`) without `otherwise none`"* contradicts `threadStats` right above it (`optional lastActivity` / `lastActivity = max(...)` with no `otherwise none`). Add *"unless filling an `optional` header field"*.

Everything else—including explicit `email: none`, `exists`/`no` restricted to `optional`/`many`, entry-filtered `for each … where`, and grammatical continuation—is spot on.

### Verdict: **HAPPY**
