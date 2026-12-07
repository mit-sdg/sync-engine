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
