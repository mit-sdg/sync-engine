# Advisor answer, round 23

## Gap 1: a required singleton that is a member of the concept's own set

**Pick: A (total read), with two tightenings.**

- **Why:** The concept creates its own forum in its own action, so the struct holds nothing, `App::start` stays as it is, and the concept needs no new start-time machinery. It reuses a fault path that already exists: `add` already answers identity 0 and records a fault. And the language doesn't grow.
- **Why not B:** The app assembler would have to build a valid `Forum` outside any action. That is concept logic leaking into the app. It also breaks as soon as `Forum` gains required relations, such as a title, because the closure would then have to fill those in too.
- **Why not C:** Every composition would have to handle a forum that can't actually be missing, and every reader of the concept would pay for it.

**Tightenings:**

1. State this as a rule: a required singleton whose type is the concept's own set has **no `Initial` field**. It must be set by the end of the first startup flow, and the existing commit check enforces that. The open question then closes as: "unset is possible only inside the first startup flow."
2. **State creation and the first startup flow must commit as one transaction.** Otherwise a crash between them leaves a stored state where a required value is unset, and later code assumes it is always set.

**What could go wrong:**

- `is_set()` on a field declared required reads oddly. Generate it only for these own-member singletons.
- Identity 0 must never be a valid member, so that a 0 escaping before the rollback is caught by member checks rather than taken as real data.
- A query that runs before the startup flow (if anything can run then) faults instead of failing at compile time. That is acceptable, but the fault message should name the singleton and say "not yet set by startup."

## Gap 2: turning text into an identity

**Pick: A (concepts never decode identity text), refined.**

- **Why:** How the app spells identities (`/posts/Posting.Posts/17`) belongs to the app, not to Linking or Authenticating. A keeps concepts independent and testable without a `WireCx`.
- **Why not B:** It gives every concept a way to know the app's encoding, and it makes building `Concepts` depend on `start`.
- **Why not C:** Parsing links out of markdown still needs Rust, so a built-in only covers Authenticating's branch, and the language grows for half the problem.

**Refinements:**

- **Don't give computations the whole `WireCx`.** The generated code knows the computation's declared output type: `seq of Target`, where `Target` is bound to `Posting.Posts`. It should pass a **typed reader for exactly that origin**. A computation then cannot produce an identity of the wrong origin, and computations never see origin names.
- **Decide what happens with dangling or foreign targets.** A computation has no state, so it cannot know whether post 17 still exists. If the member checks on `setLinks` inputs reject non-members, then editing a post that links to a deleted post faults and rolls back the edit. That contradicts "text that names no target is ignored." So either:
  - the composition filters (`where` each target is a `Posting.Posts` member), or
  - `setLinks` takes "candidates" and the generated call drops non-members.

  I prefer the composition filter: it is explicit and the checks stay strict.
- **Authenticating:** move the "an existing identity" branch to the composition as you propose. This is a fine moment to ask whether one field accepting an id *or* a name is worth keeping at all. Two requests would be simpler, though commons parity may require the merged one.

**What could go wrong:** If the reader is typed loosely, a computation can make up identities, so member checks become the only guard. Keep them on.

## Gap 3: calling a concept directly from outside a request

**Pick: A (a direct flow with no reactions).**

- **Why:** It matches what commons does, so wire fixtures run without the harness having to compensate. It keeps member checks and commit checks. Seeding, admin tools and tests all need exactly this.
- **Why not B:** Reactions running is what a request is for. If you want reactions, write a request.
- **Why not C:** It exposes `store` and the states, so every caller duplicates the member checks and the concepts' internals leak out.

**Implementation note:** Split each generated per-instance function into two parts:

1. the checked call: member checks, savepoint, concept code;
2. starting its `when` reactions.

The composition path calls both; `direct` calls only the first. This avoids a "run reactions" flag, in keeping with guideline 15 (enums over flags).

**What could go wrong:**

- **`direct` bypasses the invariants that reactions keep across concepts.** For example, `register` alone leaves a user with no profile, and it skips request-level authorization. Name it so the bypass is obvious, and document that cross-concept consistency is up to the caller.
- **Admin tools may quietly come to depend on it in production.** That is acceptable as long as it stays explicit.
- **Make sure `now` and `seed` feed the same determinism path as requests,** so fixture replays are reproducible.

## One thing I'd decide differently from all the options

For Gap 2, generated code should give each computation a reader for its declared output origin only, not the app's `WireCx`, and the composition should filter decoded identities to current members. None of the options covers either point.
