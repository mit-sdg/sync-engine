# Advisor responses: singletons, revised

Responses to `ssf-01b-singletons-revised.md`, saved verbatim from each advisor's final reply. Gemini 4 Neon could not answer (its provider quota was exhausted), so Fable 5.2 answered in its place.

---

## Opus 5.5

**1. Better or worse than C?** The revision is better. It fixes C's real flaw: under C, `optional` was used for something that is only absent before setup, so it misled readers. Now `optional` means only "absence is a meaningful state that can return." It also adds nothing new to the notation, because startup is an ordinary flow checked by the ordinary promise. It can be stated more simply still: **the empty store is never a committed state, and startup is the first commit.** Then "exactly one" is the same promise checked at every commit, with no separate startup case. Rust reads plain singletons directly, and `Window` with a required classification, which C forbade, now works.

**2. Risks and failure cases**

- **Adding a new singleton to a running application.** Version 2 of Banking adds `a Policy with a Mode is …`. The store is not empty, so `installed` does not fire, and "stored on the very first start" does not run either. Startup fails on every deploy until someone adds a `started` reaction, which then overwrites the value on every restart. The same thing happens when a whole new concept is added to an existing application. "First start" has to be tracked **per singleton**, not per store.
- **Restarts and editing.** If Terms has a `started` reaction and also an admin action `editTerms`, every redeploy silently undoes the admin's edits. Both are legitimate choices, but the author should have to pick one. The documentation should say: `started` means "deployment owns this value."
- **A failing deployment source.** If `Configuring.load` fails or returns nothing, the server does not open. Failing fast is correct, but the error must name the reaction that was expected to set Terms, not only the missing singleton.
- **Ordering inside startup.** Suppose two reactions respond to `started`: one calls `setTerms`, and another calls `Banking.recomputeQuotas`, which reads Terms. If reactions run in an unspecified order, the second one sometimes hits the "read before set" fault. Reaction order inside a flow must be deterministic, or an action that reads a singleton must run after any action that sets it.
- **Concept independence.** Whether Banking's promise holds now depends on how the application wires its startup. A concept reused in a second application fails at startup until that application wires it. That is acceptable: the failure happens at startup, not in production traffic, and the message says what to do. The specification alone just cannot show where the value comes from. A short comment in the spec ("set at startup from deployment") helps readers at no cost to the language.
- **Testing.** A concept unit test has no startup flow, so the first read of Terms fails. The generated Rust should provide a test constructor that requires every plain singleton that has no `Initial` value. Then the compiler names what a test is missing.
- **`installed` and `Initial` overlap.** Both supply a value once. If both exist, the `Initial` value is written first and the `installed` reaction then overwrites it. Two mechanisms for one job will confuse authors.
- **Changing `Initial` later has no effect** on stored data. Authors will expect it to, so the documentation must say it does not.

**3. What I would change or simplify**

1. **Apply `Initial` whenever a singleton is missing at startup**, not only on the very first start. This covers new singletons and new concepts, keeps defaults inside the concept, and preserves independence.
2. **Remove `installed`.** Concept defaults come from `Initial`, and deployment values come from `started`. If a real need for one-time setup across concepts turns up, such as creating the first admin user, add the event back then, defined per concept ("this concept's state was just created") rather than "the store is empty."
3. **Define the order of startup reactions**, or reject at load time an application where something reads a singleton during startup before anything that sets it runs.
4. **Generate only set and replace operations for plain singletons**, with no clear, so Rust code cannot even try to remove one.
5. **Keep the author's rule of thumb as written.** It is the clearest sentence in the proposal.

---

## GPT-6.2 Astra

---

**The revised design is better than option C.** It lets Banking promise what callers need to know: every request can read the current Terms. Option C made callers handle absence even in a deployment that must refuse traffic until terms are available. I would adopt the revised cardinality and make the startup contract more precise.

- **Make first installation atomic.** Apply Rust defaults inside the startup transaction, before reactions run. Record successful installation in that same commit. If configuration loading fails, both the defaults and the installation record roll back, so the next start retries installation. Use a durable installation record tied to the store. With defaults written beforehand, a failed first start could leave a nonempty store and cause an emptiness check to skip `installed` on retry.

- **Keep both events and define their order.** On first installation, finish `installed` and its reactions before dispatching `started`, all within one transaction. On subsequent starts, dispatch only `started`. Use `installed` for an editable default and `started` for a value whose authority remains deployment configuration. If both startup and an administrator write Terms, specify whose value wins on restart. Also specify whether a failed refresh should prevent service even when valid Terms already exist. The presence check alone cannot detect stale settings.

- **Handle upgrades explicitly.** Suppose version two adds a plain Window with a required Status to an existing store. `installed` has already fired, and a first-install Rust default will never run. Require the upgrade to supply Window through a migration or a `started` reaction before serving the new version. Preserve the ordinary startup check and identify the missing declaration in the failure message. Replaying all installation reactions risks overwriting unrelated user edits.

- **Give each concept one initialization contract.** Banking should own its Terms declaration and the action that accepts initial terms. Application composition can decide where the values come from. A standalone Banking test should be able to open a fresh store, supply Terms through that action, and commit startup without loading Configuring. One integration test should exercise the real deployment reaction. Test failed first startup followed by retry, restart after an edit, and upgrade from an older store. Keep the generated read nonoptional. A startup read before initialization should identify both the reader and the missing singleton so the author can correct the reaction dependency.

I would retain implicit construction for a Blocklist whose empty set already satisfies its declaration, and keep SSF free of literals. I would also change the sample diagnostic to **“Startup rolled back because Banking.Terms is missing.”** “Startup committed” tells the operator the opposite of what happened.

---

## Fable 5.2

## 1. Better or worse than option C

Better, with one gap.

It is better because `optional` now means one thing ("absence is a real state the actions must handle"), plain singletons read without unwrapping, and C's arbitrary restriction is gone.

The gap is that it only covers values known at startup. If an administrator enters the terms through a request a week after deployment, the rule of thumb sends the author back to `optional`, which is the lead designer's original objection. I think `optional` is honest there, because actions really must refuse until setup. The other way out is a fake `Initial` value, which is option D's sentinel problem moved into Rust. Check which of the real application's three singletons are deployment-supplied and which are admin-supplied before treating the objection as answered.

## 2. Risks

- **Adding a singleton to a running application.** `installed` has already fired, and `Initial` is defined as "on the very first start", so neither supplies the new value and the next deploy fails at startup. A new concept added to a non-empty store, or a new required field on an existing singleton, fails the same way. The only fix available to the author is a `started` reaction, which overwrites later edits on every restart.
- **`started` can block a healthy restart.** The store holds valid Terms, but `Configuring.load` fails because a file is missing, so the server does not open. That may be the right behaviour, but it should be a decision.
- **Ordering inside the startup flow.** One reaction sets Terms; another reads it to set up a second concept. If reaction order is unspecified, startup faults or passes depending on order.
- **Both events fire on first start.** If `installed` seeds and `started` overwrites, the result depends on an order the design has not defined.
- **Several processes.** "Before serving any request" holds per process. In a rolling deploy, a new instance's startup flow rewrites Terms while the old instance is serving.
- **Concept independence.** Banking's promise becomes an obligation on the application. That is acceptable, since it resembles a type parameter and the engine enforces it loudly. But nothing in Banking's specification says which action discharges it, and the failure appears at deploy time, not build time.
- **Testing.** A concept test has no reactions, so every Banking test needs a fixture for Terms. If the harness can seed state directly, tests can pass in states that production cannot reach.
- **Hidden starting values.** "Window starts Closed" is behaviour a reader of the specification cannot see. The "no literals" argument is also weaker here, because classification values are named in SSF.

## 3. What I would change

1. **Make `Initial` fill-if-absent per singleton, not per store.** At every start, before the startup flow, any plain singleton that is missing gets its `Initial` value. This one rule covers first install, new singletons and new concepts.
2. **Drop `installed` and keep only `started`.** With the first change, `installed` is needed only for "seeded from deployment once, then editable". Its "store is empty" trigger is wrong on every upgrade. If a real application needs that case, add the event later, defined per concept.
3. **Give plain singletons no remove operation.** Generated Rust offers set and replace only; clear exists only on `optional`. Then the commit check can fail only at startup, never in a request.
4. **Run tests through the same startup commit check.** The harness takes the starting values up front and fails with the same message when one is missing, with no back door for seeding state.
5. **Define reaction order in the startup flow,** or forbid reading another concept's singleton there.
6. **Have the startup error name the actions that can set the singleton,** so "set it during startup" is actionable.
7. **State the limit in the proposal.** Plain means "supplied by startup"; a value entered later by a person is `optional`. Without that sentence, authors will write placeholder `Initial` values to avoid unwrapping.
