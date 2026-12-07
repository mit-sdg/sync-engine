# Responses: should the composition language stay declarative?

## Opus 5.5

**Recommendation:** use the hybrid style (H), with one firm rule. Requests and reaction bodies are steps that run top to bottom. A reaction's head (`when … where …`) stays declarative: it says when the reaction applies, and if a condition there fails, the reaction simply doesn't run. The engine keeps a static graph of which actions trigger which reactions; the plain imperative style (I) gives that graph up.

## T1–T4 as I would write them

```text
request publish (session, post)
  user = Sessioning.current (session)      otherwise NotSignedIn
  check Posting.get (post).author = user   otherwise Forbidden
  publishedAt = Publishing.publish (item: post)     -- NotADraft answers NotADraft
  answer (publishedAt)

reaction ArchiveUpheldPosts
  when  Flagging.uphold (flag)
  where target = Flagging.flagDetails (flag).target
        target is Posting.Post
  then  Publishing.archive (item: target)
          otherwise NotPublished: skip

reaction UnpinReviewsOfArchived
  when  Publishing.archive (item)
  then  for each review in Reviewing.pinned (item)
          Reviewing.unpin (review)

read feed : many (post, author, title)
  each post in Publishing.published ()
    (author, title) = Posting.get (post)
```

**The rules behind these:**
- **Statements.** A body has a fixed, small set: binding (`x = …`), `check … otherwise Code`, an action call, `for each … in <query>`, `answer`, and `fail Code`.
- **Expressions.** Field access, `=`/`!=`, and `is` (type narrowing for parameters bound to several types). No loops other than over query results, no recursion, no arithmetic until a real need appears.
- **Optional results must be handled.** In a request, an `optional` query result needs `otherwise`. In a reaction head, `none` just means the reaction doesn't apply.
- **Names are bound once,** where they're used. A repeated name is an error, not an equality test.
- **Reactions fire only on success.** They run when an action completes successfully, after it, depth-first, in declaration order.

## 1. Readability for students

- **Style D (declarative rules)** keeps most of the likely causes: one rule per outcome, outcomes written as pairs of opposite conditions, repeated names meaning equality, and no "otherwise", so a request can hang with no rule matching. It also requires the student to assemble a request's behavior from several rules in their head.
- **Style I (imperative handlers)** fixes all of those; it reads like the code students already know. But it drops the central idea of concept design. "Archiving unpins reviews" has to be repeated wherever `archive` is called (from moderation, from an admin page, from a schedule), and students will miss one.
- **Style H** fixes the causes:
  - No request plumbing: one request is one block.
  - No variables declared up front and bound later; no implicit equality.
  - `otherwise` is explicit, so every path ends in an answer.
  - It's text, not builder syntax, with one word per idea.

  It keeps cascades written once. The one thing students can't see in a request is which reactions it sets off. The fix is tooling: have the compiler write out each request's whole flow, every reaction it can set off, as a tree. That directly answers "what is going on".

## 2. What each style costs

- **Knowing what an action can trigger.** In D and H it's all in the `when` clauses: cycles can be rejected at build time, and every flow can be explained. In I it can be recovered from the call graph, but only with no recursion and no indirect calls.
- **Planning reads.** All three can plan reads if they're declarative shapes. H's sequential queries are also known statically. `for each` over a query can be batched by the compiler (one query for many rows), whereas D's "fires once per row" hides that fan-out.
- **Running flows in parallel later.** This needs each flow's read and write sets per concept, which can be derived statically in D and H. I gets it only if its language stays as closed as H's.
- **Determinism.** D's unordered rules need an order anyway. H says it outright: depth-first, in declaration order. The checker should warn when two reactions on the same action write to the same concept, since their order then matters.
- **Concept independence.** All three keep it. Only D and H keep cascades written once.

## 3. Refusals and errors

The compiler knows every action's declared refusals, so it can require each one to be handled:

- **In a request,** a refusal from a called action answers with its code by default (`NotADraft`). `otherwise` can map it to another code. The request's generated client type lists every code it can answer, including those from reactions it can set off.
- **In a reaction,** a refusal must be handled explicitly: `otherwise Code: skip` (that action's writes roll back through a savepoint) or `otherwise Code: fail Code2` (the whole flow fails, and the request answers `Code2`). An unhandled refusal is a build error. This replaces D's `when X refuses` rules, which were hard to follow.
- **A failed `check`** in a request answers its `otherwise` code. In a reaction head, a failed `where` means the reaction doesn't apply.
- **Faults** are not answers: the flow rolls back, and the client gets an internal error with a trace id.
- **Request inputs.** An identity in a request that isn't a member is rejected while the request is decoded and answers `NotFound`, so bodies don't need a check for it.

## 4. What to keep and what must go, whatever the style

**Keep:**
- Reactions as independent rules attached to actions.
- Declarative reads (shapes the engine can plan).
- A static graph of what triggers what.
- One flow per request.
- Reactions fire only after success.
- Views, as named reusable queries or checks: `view mayManage (user, post)` is used with `check mayManage (user, post) otherwise Forbidden`, written once.

**Must go:**
- Implicit equality between repeated names (unification).
- Outcomes written as pairs of opposite conditions.
- Request IDs and step rules visible in the rules.
- Requests that can end without an answer.
- Variables declared up front.
- Several words for one idea.
- Embedding in TypeScript.

## Risks

- **H drifting into a general programming language.** There will be steady pressure for `while`, mutable variables, and arithmetic. Keep the statement set closed and grow it only for observed needs, or the static graph, read planning, and parallelism are lost.
- **Hidden cascades.** Reactions far from a request still surprise people. The generated flow tree must be first-class (part of the build output and of error traces), not an afterthought.
- **Fan-out cost.** `for each` that triggers reactions on every row can explode. Warn above a static depth, and report row counts in traces.
- **Order dependence** between sibling reactions on the same action. The warning above is necessary, and declaration order must survive refactoring (moving reactions between files).
- **Defaults for refusals.** Passing refusals through by default in requests exposes concept codes in the API. That's fine for teaching, but for stable APIs offer a mode where a request must list its answer codes.
- **Persistence and the wire protocol.** A request's answer codes become a public contract. Renaming a concept's refusal code changes the client type, and the build should flag it.

## GPT-6.2 Astra

**Choose H: declare what triggers a reaction and what rows a read returns; write a request or reaction body in execution order.** A student should find “Why was this request forbidden?” in one request, and “What happens whenever a post is archived?” in one reaction. D scatters the first answer across rules; I scatters the second across callers.

I would teach T1–T4 like this (`let` binds a fresh name; `==` compares values):

```text
request publish(session, post)
  let user = Sessioning.current(session) otherwise fail SignedOut
  let p = Posting.get(post) otherwise fail NotFound
  check p.author == user otherwise fail Forbidden
  let at = Publishing.publish(item: post)
    on refusal NotADraft fail NotADraft
  answer at

reaction ArchiveUpheldPosts
  when Flagging.uphold(flag) succeeds
  let details = Flagging.flagDetails(flag) otherwise skip
  when details.target is Posting.Post as post
  Publishing.archive(item: post)

reaction UnpinReviewsOfArchived
  when Publishing.archive(item) succeeds
  for each review in Reviewing.reviews(item)
    Reviewing.unpin(review)

read feed : many (post, author, title)
  from post in Publishing.published()
  join p in Posting.get(post)
  select (post, p.author, p.title)
```

Here `skip` means this reaction has nothing to do; the type guard likewise excludes comment flags. Neither is a request failure. The feed uses an inner join: a published identity with no posting row contributes no result. If absence is an error rather than a filter, the author should have to say so.

**For students.** Text syntax helps all three styles, but removing the TypeScript builder alone does not fix D. Even with local bindings and explicit equality, sibling rules still require the author to prove that exactly one outcome matches. An expired session is an easy third case to miss when writing “author” and “not author.” I and H put that case at the optional read and eliminate request IDs, step-completion rules, and paired negative conditions. I is familiar locally, but remembering to call `archivePost` rather than `Publishing.archive` is an application-wide obligation. H keeps that obligation off callers. Keep reusable, named, read-only conditions and response shapes; don’t make authors learn a second rule language to define them.

**Flow semantics.** A request owns its answer. Check that every path answers or fails exactly once; an answer becomes visible only after commit. A failed request check or unhandled refusal rolls back the flow. Allow a refusal to propagate without a clause if it is in the request’s declared errors; require a mapping otherwise, including for refusals reachable through reactions. Unlike a global D refusal rule, a mapping at the call says *whose* `NotADraft` it handles. A fault always aborts. Initially allow refusal handlers to fail the request, not to continue after potentially partial writes. Reactions cannot answer. Allow `skip` guards before effects, not as an ambiguous way to abandon half a cascade.

**Execution and checking.** Trigger on each successful action invocation, not on attempted calls or final state differences. Run its reactions to completion before the caller’s next statement, in the same transaction. Snapshot a `for each` collection at loop entry in defined query order: unpinning must not change which reviews the loop visits. Give sibling reactions a documented stable order, visible in the flow trace. Determinism does not make siblings independent: if correctness requires A before B, put the two steps in one body rather than relying on the tie-breaker.

D and H both expose an action-to-reaction graph. With named calls, no dynamic dispatch, and bounded iteration over query results, the compiler can show *possible* cascades and reject trigger cycles conservatively at first; a trace shows which guards actually passed. Restricted I can also have a static call graph, but it cannot tell whether a caller *forgot* a cascade. None of the styles needs cross-concept calls inside concepts.

**Optimization boundary.** Keep reads declarative so the compiler can batch T4’s posting lookups without changing its meaning. Don’t treat T3 as a relational join to reorder: each `unpin` is an observable action that may trigger more work. Nor does declarative syntax alone make concurrent requests safe. Parallel flows need isolation or conflict detection across the whole cascade, including query ranges. Compile the simple sequential semantics first; optimize where the same answers, effects, and refusal behavior can be preserved.

## Gemini 4 Neon

### Recommendation: **Style H (Hybrid)** — declarative triggers & reads, sequential bodies

Do **not** keep Style D for everything, and do **not** drop reactions for Style I. Adopt **Style H**, refined with three distinct constructs (`request`, `reaction`, `read`) and explicit handling of optional queries and refusals.

---

### 1. Students: readability and writability

**Style H wins decisively.** Students struggle with Style D not just because of TypeScript syntax, but because modeling a linear request as unordered, disjoint rules forces them to invert control flow mentally:
- Style D keeps the worst failure modes: split sibling rules (`PublishOwnPost` / `PublishOthersPost`), opposite-condition pairs (`mayManage` / `mayNotManage`), silent hangs when no rule matches, and implicit unification.
- Style I reads cleanly in isolation, but breaks concept modularity: students forget to call helper `archivePost` instead of `Publishing.archive`, silently dropping cascades.
- Style H removes **every** documented pain point—no request IDs, no chained step rules, no implicit equality, top-to-bottom variable binding, and compiler-checked `else` paths so requests cannot hang—while keeping the core insight of concept design ("write a cascade once as a reaction").

---

### 2. Engine and design costs

| Concern | Style D | Style I | Style H |
|---|---|---|---|
| **Static trigger graph & cycles** | Exact | Lost across helpers | **Exact** (`when Action` → static action calls; no `while`/recursion) |
| **Read planning & batching** | Good (`where` joins) | Poor (arbitrary loops) | **Good on `read`** (declarative); analyzable on sequential bodies via data-dependency IR |
| **Future parallel flows** | Static read/write concept sets | Hard to separate | **Same as D**: transitive closure of reactions yields each flow's read/write concept set |
| **Determinism** | Unordered sibling rules | Call order | **Deterministic** if you fix dispatch order (FIFO action queue + declaration order for sibling reactions) |
| **Concept independence** | Preserved | Broken | **Preserved** |

---

### 3. Refusals, checks, and answers

Treat **requests** and **reactions** differently—this is where Style D broke down most:

- **In `request`:**
  - Missing optional queries and failed `check`s require `else <Error>`, immediately rolling back and answering `<Error>`.
  - An action refusal **propagates by default** as the request's error answer (rolling back the flow), unless overridden with `on Code -> ...`.
  - The compiler verifies every path reaches `answer` or an error (no hanging requests).
- **In `reaction`:**
  - `check` / `else skip` acts as a guard: if false, the reaction simply does not fire (no rollback).
  - Refusals on actions called inside a reaction must be **handled explicitly** (`on AlreadyArchived -> skip` vs `abort`), because silently rolling back an unrelated trigger (`Flagging.uphold`) or silently ignoring a real invariant failure are equally dangerous.

---

### 4. What must stay vs. what must go

- **Must keep from declarative:** event-driven `when` reactions; a closed, non-Turing-complete language (only bindings, `check`, bounded `for each`, action calls); purely declarative `read`s; atomic transactional flows; reusable pure `guard`/shape definitions (for the 55 conditions / 75 shapes in real apps).
- **Must go:** encoding requests as sibling rules; paired negated conditions; implicit unification; global `when Action refuses ...` rules; one overloaded keyword (`rule`) for three different jobs.

---

### T1–T4 in refined Style H

```text
-- T1: request
request publish (session, post) : (publishedAt)
  user = Sessioning.current (session) else Unauthorized
  (author, _) = Posting.get (post) else NotFound
  check author = user else Forbidden
  (publishedAt) = Publishing.publish (item: post)   -- NotADraft answers & rolls back
  answer (publishedAt)

-- T2: reaction
reaction ArchiveUpheldPosts
  when Flagging.uphold (flag)
  (target, _) = Flagging.flagDetails (flag) else skip
  check target is Posting.Post
  Publishing.archive (item: target)
    on AlreadyArchived -> skip

-- T3: cascade over rows
reaction UnpinReviewsOfArchived
  when Publishing.archive (item)
  for each review in Reviewing.reviews (item)
    Reviewing.unpin (review)
      on NotPinned -> skip

-- T4: declarative read (pure, plannable)
read feed : many (post, author, title)
  from post in Publishing.published ()
  join (author, title) = Posting.get (post)
  select (post, author, title)
```

---

### Risks to watch

1. **Order dependence among sibling reactions:** If two reactions on `Publishing.archive` both mutate the same concept, behavior depends on dispatch order. Fix a deterministic queue order (BFS + declaration order) and emit a compiler warning when sibling reactions share a write target.
2. **Reaction cycles:** Static `Action → Reaction → Action` analysis should reject cycles by default (or require an explicit bound/guard) before runtime.
3. **Creep toward a general programming language:** Sequential bodies tempt requests for `while`, mutable variables, and arithmetic. Refuse them—complex logic belongs inside Rust concepts, not compositions.
4. **N+1 reads under persistence:** Keeping `read` declarative protects client queries, but `for each` inside reactions/requests can still issue per-row queries unless the compiler batches independent lookups.
