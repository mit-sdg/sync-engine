# Responses: faults that concept code has to handle

## GPT-6.2 Astra

**1. Inventory.** Yes, with two reachability corrections. Inside a generated `Tx`, the operations returning `Err(Fault)` are owned-table `add`/`reserve` and required-singleton `get`. Allocation can exhaust a `u64` counter **per origin**, not per store. Its `WrongStore` and non-owner `NoReservation` branches are engine defenses: generated state constructs the origin in the same store, checks the flow before issuing `Tx`, and exposes allocation only on owned tables. `Store::new` and origin creation can also exhaust counters, before concept execution.

Bad `fill`, missing-member edits (including a missing enclosing pair), field access on an unset required singleton, and non-startup `try_get` record faults without returning `Err`. An ambiguous unique lookup on `Tx` records a fault and returns the first match; on `ReadTx` it returns `None` without recording anything. `StartupRequired` is an entry check; `Promise` is a commit check. Those distinctions matter: the first recorded fault already beats even a returned refusal in `Store::run`.

A stale, removed, or reserved-but-unfilled ID gives `get(id) == None`, **not a fault**. An exactly-one query needing that row therefore has a problem even with an inexhaustible allocator and successful startup.

**2. Remove failures where there is an actual invariant.**

- Keep store checking at entry and allocation methods only on owned handles. A non-`Copy`, table- and flow-bound `Reservation` with `id()` and consuming `fill(self, row)` could prevent double/wrong fills; an abandoned reservation still needs the commit check. For allocation itself, keep `add(row) -> Result<Id, Fault>`. At exhaustion there is no fresh ID to return. Preallocating at entry only solves this with a proven bound on allocations, including reactions.
- For ordinary required singletons, separate `StartupTx::limits().try_get() -> Option<View>` from `ReadyTx::limits().get() -> View`. Require a real initial row before issuing ready handles; store a `Limits`, not an `Option<Limits>`, in ready state, with replacement but no clear. No invented `Default`. This costs a distinct initialization API. It does **not** automatically work for a required subset singleton: removing its base member can empty it mid-flow. Require atomic replacement or keep that read fallible.
- Preserve `get(id) -> Option<View>` for membership tests; add `require(id) -> Result<View, Fault>` when membership is promised. If absence is normal, specify an optional query result or a named action refusal. If `flag_details` promises one row for a current flag, validate at invocation or use `require` at the read; a `FlagId` alone is not proof. Don’t reject all nonmembers at entry: some actions establish membership.

**3. Recommendation.** Keep faults out of the *specification*, not out of Rust control flow. Generate `Result<T, Fault>` for non-refusing actions and `Result<T, Stop<R>>` for refusing ones, with `From<Fault> for Stop<R>` so allocation and required reads use `?`. Give partial exactly-one query implementations the same fault exit. Make ambiguous lookup `Result<Option<Id>, Fault>` on both handles: “none” is a valid answer, not “two.” Keep sticky write faults and commit checks as backstops. A dispatcher running a query in a flow must propagate its fault to the flow owner; `ReadTx` need not become mutable.

A reaction may branch on a **refusal**, never on a fault as though it were a refusal. If it handles refusal and continues, require refusal before writes or roll back the callee’s writes to a savepoint. Persistence must preserve identity non-reuse across rollback and restart, and report commit failure even after actions succeeded. For outside effects, commit an outbox entry with state and deliver idempotently afterward: neither `?` nor rollback can unsend a request.

## Gemini 4 Neon

### 1. Is the inventory right?

Inside `Tx`, only **two** faulted operations currently force concept code to fabricate a value:
- **Allocation** (`add`/`reserve`): `WrongStore`, `IdentityExhausted`, unowned-table `NoReservation`.
- **Required singleton reads** (`LimitsTx::get`): `MissingSingleton`—and on `ReadTx`, `LimitsRead::get` returning `Option` creates the same problem.

All other in-`Tx` faults (`MissingMember`, `AmbiguousLookup`, `StartupOnly`, `fill`’s `NoReservation`) are recorded silently; `StartupRequired` and `State::tx`'s `WrongStore` stay at the boundary.

**The missing-identity case is distinct and worse.** When an action (with no refusal) or an exactly-one query (`flagDetails(Flag) : (Target, Stage)`) receives a non-member `Id`, `get(id)` returns `None`, forcing fallback data. Worse, `ReadTx` cannot record faults, so a query silently returns fabricated values to callers with no failed commit to catch it.

---

### 2. Fixing each on the Rust side

Most current `Result<_, Fault>` returns are eliminable without changing action signatures:

1. **Wrong-store origin & unowned tables (`WrongStore`, `NoReservation`):**
   - Validate identity-origin store ownership once at `State` construction / registration, not per `add`.
   - Do not generate `add`/`reserve`/`fill` on tables the concept does not own.
   - Eliminate bad `fill` with a typed reservation token:
     ```rust
     fn reserve(&mut self) -> Reservation<SessionId>;
     impl<Id> Reservation<Id> { pub fn id(&self) -> Id; }
     fn fill(&mut self, r: Reservation<SessionId>, row: Session);
     ```
     *Cost:* Slightly more verbose `reserve`/`fill`; unfilled reservations are still caught at commit.

2. **Allocation (`IdentityExhausted`):**
   ```rust
   fn add(&mut self, row: Session) -> SessionId;
   fn reserve(&mut self) -> Reservation<SessionId>;
   ```
   A 64-bit counter won't legitimately exhaust; if it ever does, record `IdentityExhausted` on `Tx` and return a sentinel `SessionId` (matching `MissingMember`/`AmbiguousLookup`, panic-free).
   *Cost:* Code after `add` runs with a sentinel ID until commit fails.

3. **Required singletons (`MissingSingleton`, `StartupOnly`):**
   Split startup from normal transactions at the type level. Startup commits promise that all required singletons exist; normal flows only run after startup commits, so normal handles are infallible:
   ```rust
   // Normal Tx / ReadTx (no try_get at all)
   impl LimitsTx<'_>   { fn get(&self) -> LimitsView<'_>; fn set(&mut self, row: Limits); }
   impl LimitsRead<'_> { fn get(&self) -> LimitsView<'_>; }

   // StartupTx only
   impl LimitsInit<'_> { fn try_get(&self) -> Option<LimitsView<'_>>; fn set(&mut self, row: Limits); }
   ```
   *Cost:* Startup uses a separate `StartupTx` type (or required singletons are initialized via a dedicated startup hook).

4. **Missing input identity:**
   Cannot be hidden in `Tx`—it is a contract gap. Fix it in one of two ways:
   - **Preferred (SSF-level):** If unknown IDs are possible, the spec must declare a refusal (`refuses NotFound`) or a 0-or-1 query (`Option<...>`).
   - **Pre-validated inputs:** If the spec asserts membership as a precondition, have the generated wrapper resolve the row before invoking the concept (faulting at the boundary if absent):
     ```rust
     fn flag_details(&self, tx: &ReadTx<'_>, flag: FlagView<'_>) -> (Target, Stage);
     ```
     *Cost:* Requires SSF to distinguish "must be a member" parameters, and query entry points must return `Result<T, Fault>` to callers.

---

### 3. What is left, and return-type decision

Do **all of #2 regardless**—those faults shouldn't exist in concept code either way.

What remains unremovable is: (a) **mid-body halting** on fault, (b) **fallible storage reads** once persistence arrives, and (c) **missing-member faults** if you allow total queries/actions on unvalidated IDs.

- **Keep faults out of action return types** *only if* you commit to three engine invariants:
  1. All reads inside `Tx`/`ReadTx` are infallible (persistence loads eagerly/snapshotted *before* entering concept code).
  2. Missing-member inputs are handled by SSF (`Option`/refusal) or wrapper pre-resolution.
  3. The runtime aborts the flow *between* every action/reaction step if `tx.has_fault()`, and external effects are strictly deferred until post-commit.
- **Otherwise, put faults in return types now:**
  ```rust
  pub enum Stop<R> { Refused(R), Faulted(Fault) }
  impl<R> From<Fault> for Stop<R> { ... }
  impl<R> From<R> for Stop<R> { ... }

  fn start(&self, tx: &mut Tx<'_>, subject: Subject) -> Result<Token, Fault>;
  fn publish(&self, tx: &mut Tx<'_>, item: Item) -> Result<Time, Stop<PublishRefusal>>;
  fn flag_details(&self, tx: &ReadTx<'_>, flag: Flag) -> Result<(Target, Stage), Fault>;
  ```
  Even with #2 done, `Stop<R>` is a small uniform cost that gives `?` immediate short-circuiting and future-proofs queries and persistence.

---

### 4. Risks for later work

- **Compositions:** Mapping a fault into a refusal (`AlreadyOpen`) causes reactions to execute business recovery paths on bugs. Continuing after a silently recorded fault leaks sentinel/default outputs into downstream reactions unless the runner checks `tx.has_fault()` after every single action call.
- **Persistence:** Lazy storage reads can fail (I/O, corruption, serialization). If `get()` hides a storage error as `None` + recorded fault, concept code treats it as "not found" and returns a bogus refusal. Either keep storage reads outside `Tx` (eager snapshot/load) or put `Fault` in `Result`.
- **Outside world:** Rollback cannot undo an HTTP call or email. If an action continues past a recorded fault with a sentinel ID or fabricated value, it can emit corrupted external effects before commit fails—unless external effects are strictly buffered (outbox/effect list) and dispatched only after commit succeeds.

## Opus 5.5

**1. Is the inventory right?** Mostly, but several entries can't actually happen inside a `Tx`.

| Fault | Can concept code hit it? | Does it have to make up a value? |
|---|---|---|
| `WrongStore` in `add`/`reserve` | No. Once `State::tx` has checked the store, every slot belongs to the flow's store. | — |
| `NoReservation` from `add`/`reserve` | No. `add`/`reserve` are generated only for owned sets; Vouching's `User` set gets `add(id, row)`/`set` instead. | — |
| `NoReservation` from `fill` | Yes | No, it's recorded silently |
| `IdentityExhausted` | Only in theory (2⁶⁴ per origin) | **Yes**, through `add`/`reserve`'s `Err` |
| `MissingSingleton` | Only during startup. After startup commits, a required singleton is always set, and concept code has no `clear` for one. | **Yes**, through `get()`'s `Err` |
| `MissingMember` | Yes | No, setters and `update` record it silently |
| `AmbiguousLookup` | Only if this flow already broke uniqueness, and then the commit fails anyway | No |
| `StartupOnly` | Yes | No |

So the faults that force a made-up value are the two you named: allocation and required singleton reads. Two more cases of the same shape aren't faults today:

- **A non-member input identity, then a field read.** `SessionId`/`FlagId` can't be constructed by hand, but they go stale after `remove`. `flag_details` invents a row; Sessioning's `refresh` returns the input token for an unknown or expired token.
- **The concept's own arithmetic.** In Sessioning, `token.next()` can overflow, and the code then removes the session and returns `Token::default()`.

There's also a silent gap: `TableRead::find_parts` returns `None` when it finds two members. On committed state that can only happen if the stored data is corrupt.

**2. Fixes on the Rust side**

```rust
// Allocation: total. On exhaustion, record the fault and return a dead id
// (number 0, never issued). Later edits on it record MissingMember; the flow fails.
fn add(&mut self, row: Session) -> SessionId;
fn reserve(&mut self) -> SessionId;

// Plain required singletons: supplied when the state is created, so always present.
pub struct Initial { pub limits: Limits }
impl State { pub fn new(store: &mut Store, initial: Initial) -> Result<Self, Fault>; }
impl LimitsTx<'_> { fn get(&self) -> LimitsView<'_>; fn set(&mut self, row: Limits); }
// try_get moves to a StartupTx and leaves Tx (no StartupOnly fault).
// Exception: a required singleton that refers to a member can't be given before startup.
// For those, the dispatcher checks presence and raises MissingSingleton before calling the impl.

// Input identities are checked by the generated dispatcher, not the impl.
// An owned-set id parameter that isn't a member is a misuse, so it's a fault,
// and the impl isn't called. Queries get a proof:
fn flag_details(&self, tx: &ReadTx<'_>, flag: FlagView<'_>) -> FlagDetailsRow; // flag.id()
// Callers get: Result<FlagDetailsRow, Fault>
// Actions get `Member<FlagId>`, valid for the action: views and setters taking it can't
// fail, and `remove(m: Member<FlagId>)` consumes it.
```

A concept that wants "not found" as a normal outcome should take a value (a `Token`), not an id, and declare a refusal. Sessioning's `refresh (Token) : (Token)` should declare refusals for unknown and expired tokens. The current spec forces the made-up value.

What these cost:
- Configuration moves from the startup flow to state creation.
- One more generated type, `Member`.
- A dead id can travel to the end of a flow that's already failed.
- The dispatcher has to tell whether a fault was raised during this particular call (a fault count before and after).

**3. What's left, and my recommendation**

What remains is the concept's own "can't happen" branches (the overflow above) and a read after its own `remove`. Both are small and better fixed in the spec or with a `Member` proof.

**Keep the decided signatures.** Add one dispatcher rule:

> If a call recorded a fault, its caller gets `Stop::Faulted(fault)`. The impl's output or refusal is thrown away.

```rust
// generated, caller side only
pub enum Stop<R> { Refused(R), Faulted(Fault) }
fn publish(&self, flow: &mut Flow, item: Item) -> Result<Time, Stop<PublishRefusal>>;
```

Faults are recorded where they're raised; the `Stop` type only gives callers control flow. So a swallowed `Err` (like Flagging's `map_err(|_| AlreadyOpen)`) still can't reach a reaction. Putting `Stop` into the impl traits buys only `?`, and that's nearly worthless once the engine faults are unreachable or total. It would also put `Fault` in every implementor's vocabulary and invite `Err(Stop::Refused(..))` mistakes. Separately, `Fault::new` is `pub`; make it engine-only so concept code can't forge faults.

**Risks**

- **Compositions.**
  - A reaction to a refusal inside a flow needs nested rollback: a savepoint (a mark in the undo log) for each action call. Today a refusal rolls back the whole flow.
  - The "faulted call returns `Faulted`" rule is what stops reactions from acting on fake refusals. It has to land before syncs do.
  - Decide whether a reaction may catch `Faulted`. I'd say never.
- **Persistence.**
  - Identity counters must be saved and never reused, including numbers leaked by rolled-back flows.
  - Loading has to re-check every promise; otherwise `find_parts` (ambiguity → `None`) and required singletons quietly lose their guarantees.
  - Adding a required singleton to an existing schema needs a migration value, the persistent counterpart of `Initial`.
- **Concepts that touch the outside world.**
  - External failures are declared refusals, never faults.
  - Side effects must wait for commit (an outbox), because a flow that later faults must not have sent the email. That's also what makes a dead id or discarded output safe.
- **Dead ids** are safe only while every path that uses an id either records a fault or reads `None`. Keep that true as handles are added, and test it.
