### Gap 1: Required singleton of a concept’s own member

**Pick: A (Total read)**

**Why:**
- Fits the engine’s existing total-API rule: `add`/`reserve` already record a fault and return `0`, and commit checks already enforce invariants. `get()` doing the same keeps fault handling uniform and leaves `Hosting` stateless.
- Preserves concept independence and invariants. Option B lets `App::start` mint a raw `Forum` outside `Hosting`’s actions (`start.hosting.forums().add()`), which breaks down as soon as a `Forum` has required fields or action-enforced invariants, and adds closure/reservation-handle complexity to `App::start` for a rare case.
- Avoids weakening the SSF model (Option C), which would force every composition and caller to handle a `None` that cannot exist after startup.
- Works uniformly for any identity-typed required singleton (own set or parameter set), while value-typed required singletons stay in `Initial`. Generate `is_set()` only on these startup-deferred identity singletons so value singletons stay strictly non-optional.

**What could go wrong:**
- **Startup ordering:** If another `when started` reaction calls `Hosting.forum()` before `Hosting.ensureForum()` runs, it faults at runtime instead of failing to compile.
- **Forgotten initialization:** Omitting the `when started` reaction compiles cleanly and only fails at `App::start`’s commit check.
- **Post-fault sentinel `0`:** Until rollback, concept code still runs with identity `0` (same discipline as `add`—it must stay panic-free).
- **Dangling deletion:** If `Forums` ever allows removal and the hosted forum is removed mid-transaction, `get()` still returns the removed id until commit catches it.

---

### Gap 2: Turning text into an identity

**Pick: A (Concepts never decode identity text)**

**Why:**
- Preserves concept independence. Parsing `[see](/posts/Posting.Posts/17)` embeds app routing and Markdown syntax; accepting a wire user ID in a username field is an API compatibility quirk. Neither belongs in reusable `Linking` or `Authenticating` concepts (Option B leaks wire formats into concepts and adds a closure to `App::start`).
- Matches the stated role of computations ("pure functions… may use fixed configuration the application gives them at startup")—`WireCx` is fixed startup configuration.
- Keeps the language small. Option C adds a built-in that still cannot replace a Rust computation for `Linking`’s Markdown/URL extraction.

**What could go wrong:**
- **The wire-valid vs. live-member gap (main risk):** A pure computation with `WireCx` has no store access. It can check wire syntax and origin, *not* whether the decoded ID is currently a live member of the set.
  - In `Linking`, `[dead](/posts/Posting.Posts/99999)` decodes to a syntactically valid `Target` ID; if `Linking.setLinks(source, targets)` runs generated input member checks on `targets`, one dead link in a post will reject/fault post creation or editing instead of being ignored. The composition will need to filter `targets` to live members (or `setLinks` must not treat missing targets as an error).
  - In `Authenticating`, `"Authenticating.Users/99999"` decodes to a `User` ID that is not a member; passing it to an `Authenticating` query must not trip a strict member-check fault before falling through to username lookup.
- **Cross-origin decoding:** Passing the whole `WireCx` lets a computation decode an ID from the wrong set (e.g., a `User` ID inside a post link) unless the decoder checks the expected origin or generated code validates origins on computation outputs.
- **Repeated composition logic:** Every request that accepts `Authenticating`’s `Ref` must repeat the "try wire ID, else username lookup" flow unless compositions can share that lookup.

---

### Gap 3: Calling a concept directly from outside a request

**Pick: A (A direct flow, no reactions)**

**Why:**
- Gives immediate, clean parity with commons’ fixture steps (`register-user`, `Trashing.trash`, etc.) without forcing the harness to undo reaction side effects (Option B).
- Keeps `store` and `states` encapsulated inside `App` and guarantees every direct call still gets transactions, savepoints, input member checks, and commit checks—unlike Option C, which would duplicate engine plumbing in every harness and risk silently corrupting state.
- Minimal codegen: the per-instance action/query wrappers already exist; `Direct` just invokes them without reaction dispatch.

**What could go wrong:**
- **Silent cross-concept drift:** If admin tools or data seeders use reaction-free `app.direct`, cascades, links, counters, and audit reactions will not run, silently breaking cross-concept invariants.
- **Architecture erosion:** Exposing every concept action directly on `App` invites writing ad-hoc multi-concept Rust flows in `app.direct` instead of declarative `.composition` requests and reactions.
- **Closure error vs. rollback semantics:** If step 1 (`Authenticating.register`) succeeds and step 2 (`Profiling.createProfile`) returns a domain error (not a fault), the API must clearly define whether returning `Err` from the closure rolls back the whole direct flow (it should, or make abort explicit) rather than committing half of `register-user`.
- **Fixture wire translation:** Wire harnesses will still need read-only access to `WireCx` (e.g., `app.wire()`) to translate fixture ID strings to and from typed IDs.

---

### One thing I would decide differently from all options given

Don’t lump tests, seeders, and admin tools into the same reaction-free escape hatch in Gap 3: give `app.direct` an explicit two-variant mode (`Reactions::Run` vs `Reactions::Skip`, or gate the reaction-free entry point clearly as `direct_without_reactions`) so fixtures and isolated tests can opt out of reactions while seeders and admin tools run them by default and keep cross-concept invariants intact.
