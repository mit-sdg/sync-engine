# Responses: reads written in code

## Opus 5.5

**Recommendation: C, built on top of A.** Keep one code-backed form, the computation. Widen it as option A suggests: it may take lists and rows and return `optional` or `many` results. Then let it declare `reads Concept, …` when it has to look things up as it goes. That adds one keyword and no new kind of declaration. Students can learn it as "a computation is code, and `reads` says what it may look at".

A alone isn't enough. It can't make **reads that depend on the data**: walking a chain whose next step depends on the last result, across two concepts, or looking things up by keys computed along the way (ranking by terms, then fetching matches). A view could hand everything over up front, but that means passing whole sets (every node, every trashed item). The cost would grow with the size of the state, not with what the read actually needs. A works in principle, but not at scale.

B adds a second code-backed form (a view with no body) that differs from a computation only by its reads. That's two forms where one will do.

### Syntax

```text
computation relayLegs (relay: Relaying.Relay)
    : many (leg: Relaying.Leg, runner: Rostering.Runner, distance: Relaying.Distance)
  reads Relaying, Rostering

view relayCard (relay) : (legs, total)
  legs = relayLegs (relay)
  total = sum (for each l in legs select l.distance)
```

It's called like any view or computation, in views, heads, and steps. A computation without `reads` stays exactly as in v9.

The generated trait method gets a read-only handle that exposes **only the declared concepts' queries**: their public signatures, not their state. So the code makes the same calls a view could, just with loops.

```text
fn relay_legs(&self, reads: RelayLegsReads<'_>, relay: Relay) -> Vec<RelayLegsRow>;
// reads.relaying().legs(relay), reads.rostering().runner(...)
```

### What stays true

- **The static picture.** The concepts a computation reads are declared, so read sets, order checks, flow trees, and parallel flows later all work per concept. The computation shows in the flow tree as a single node that reads Relaying and Rostering.
- **No actions.** The handle has no write methods and can't record faults.
- **Concept independence.** The code sees queries only, so a concept's state stays private to it.
- **Testability.** A computation without `reads` is a plain unit test. One with `reads` is tested against a store with fixtures, through the same generated query handles.
- **Recursion of unknown depth over one concept** stays that concept's query, as A says.

### What it cannot do

- Write, or call actions.
- Read a concept it didn't declare. The handle has no method for it.
- Call views. If it needs a view's result, the caller passes it in, as in A.
- See time or randomness, unless they're passed in (`now` as an input).
- Escape the flow. It reads the current flow's state, as a view does.

### Risks

- **It becomes the default.** Students may write everything as computations and lose the declarative reads. Teach views first. The flow tree should mark code-backed reads, and a review can ask why each one isn't a view.
- **Determinism can't be fully enforced.** Rust code can still read the clock or do I/O. Make it a rule, enforced by review and lints (no `std::time`, no I/O in computations), and generate the trait so that inputs plus reads are all the code receives.
- **Missing members.** Under v9, a `: (…)` query given a non-member answers `<Type>NotFound` in a request. Code can't fail a request, so the handle should return `Option` for any query whose input is an owned identity. The computation then decides: leave the row out, or return none per its own signature. Write that rule down, or code-backed reads will turn stale links into faults again.
- **Hidden cost.** A loop of queries inside code can't be batched or planned. That's acceptable for the rare case, and showing the code-backed read in the trace with its query count makes it visible.
- **"Never missing" no longer holds in general.** It stays true for computations without `reads`. A computation with `reads` follows its declared `: (…)`, `optional`, or `many`, like a view.

## Gemini 4 Neon

### Recommendation: **Option B — bodyless `view` with `reads`**

Keep `computation` strictly pure (no state, never missing), and allow a `view` to omit its body and declare `reads ConceptA, ConceptB` instead, implemented in host code with read-only access to those concepts' declared queries.

**Why B beats A and C:**
- **Over A (wider computations):** A cannot do adaptive cross-concept graph walks or early-stopping filtered scans without materializing entire tables into a view first—and passing lists of rows into computations would force `.sync` to add structural row-type syntax. B covers every algorithmic read while adding **zero** type-system complexity.
- **Over C (`computation ... reads ...`):** C blurs the clean line between pure functions and state reads, and forces `computation` to duplicate all four `view` return shapes (condition, total row, `optional`, `many`). B adds **zero** new top-level forms and **one** plain English keyword (`reads`), with no host-language jargon ("Rust", `extern`).
- **Static guarantees stay intact:** Declaring `reads Relaying, Rostering` gives the compiler the exact read set for Section 9's sibling/step warnings, flow trees, and future parallel flow scheduling.

---

### Exact syntax and example

Like `computation`, a code-backed `view` writes its full input and output types (since it generates a host trait method) and supports all four `view` header shapes (condition, `: (fields)`, `: optional (fields)`, `: many (fields)`).

**Declaration:**
```text
view relayLegs (relay: Relaying.Relay)
  : many (leg: Relaying.Leg, runner: Rostering.User, distance: Relaying.Meters)
  reads Relaying, Rostering
```

**Use (identical to any `.sync` view):**
```text
request relaySummary (session, relay)
  user = signedInUser (session) otherwise NotSignedIn
  check relay in Relaying.Relays otherwise RelayNotFound
  legs = relayLegs (relay)
  answer (relay, legs)
```

The build generates a `Views` trait method receiving only read-only query handles for `Relaying` and `Rostering` (never `Tx`, never raw tables, never other concepts). The host return type enforces the header's cardinality directly (`bool`, `Row`, `Option<Row>`, `Vec<Row>`), so a `: (fields)` view remains statically total.

---

### What it cannot do (by design)

- **Mutate state or call actions:** It receives query-only handles; side effects are impossible.
- **Bypass concept encapsulation:** It calls only declared queries (and set-membership checks) of the listed concepts, never internal state tables.
- **Access ambient `now`, `random`, or I/O:** Any time value must be passed explicitly as an input, keeping reads deterministic over the flow's snapshot.
- **Participate in automatic query planning/batching:** Its internals are opaque to the `.sync` planner.

---

### Risks

1. **Escape-hatch overuse:** Students or teams may drop to `reads` instead of writing declarative views, losing readability and automatic read batching. *Mitigation:* mark code-backed views in flow trees and teach them strictly for algorithmic reads (graph walks, custom ranking, cross-concept diffs).
2. **Coarser order warnings:** Because the compiler sees only `reads A, B` (not which queries run on which branch), Section 9's read/write warnings treat the view as reading all listed concepts—acceptable, and encourages minimal `reads` lists.
3. **Hidden `<Type>NotFound` inside host code:** If host code calls a `: (…)` query with a non-member identity, the query handle must propagate `<Type>NotFound` (e.g., via `Result`) so v9's request-vs-reaction rule still holds.
4. **No urgency to build first:** Given 0 uses in commons, freeze the syntax in the spec now, and implement it only when a real app hits a read views cannot express.

## GPT-6.2 Astra

**Choose B: a read across concepts is a `view`, whether its body is written in `.sync` or in code.** Keep `computation` pure. Add one clause, `reads`, in place of the view body; no `extern`, no host-language name. Require full input and output types because there is no body from which to infer them.

```text
view relayLegs (relay: Relaying.Relay) : many (leg: Relaying.Leg,
                                               runner: Rostering.Runner,
                                               distance: Relaying.Distance)
  reads Relaying, Rostering

request showRelay (relay: Relaying.Relay)
  answer relayLegs (relay)
```

Callers see an ordinary view: the same cardinality, named response fields, and missing-value rules. The simple distinction for students is: **a computation works on values you give it; a view can look things up.**

**Why not A alone?** Use A’s approach first for scoring or diffing two lists: gather the rows in a view and pass them to a pure function. But consider a walk starting at one relay leg where each result determines the next lookup in the *other* concept. If both concepts offer only keyed queries and neither enumerates all edges, the `.sync` body cannot gather the inputs at any fixed depth. Even where enumeration exists, “read both entire tables” is a poor requirement for visiting six reachable legs. A query inside one concept cannot solve that without breaking concept independence. C solves it, but turns “computation” into two different contracts while recreating view semantics for the stateful one.

**Implementation contract:**

- Generate a reader scoped to the current flow, exposing **only the declared concept instances’ public queries**. No raw tables, action handles, store, or fresh transaction. Every lookup sees the same state a declarative view would see at that call site. A query boundary failure propagates through the view with v9’s caller-context rules; code cannot turn it into an empty result.
- Count both listed instances as possible reads at every call for sibling-order diagnostics and future conflict analysis. This is a conservative dependency list, **not a query plan**: the compiler cannot see which keys the walk visits, batch hidden lookups, or infer a useful result order. Require deterministic output order; test with actual concept state, including cycles, missing members, and ties.
- This still cannot read data the concepts do not expose, mutate state, or perform outside work as a supported operation. Read-only handles prevent engine writes through the supplied API; they do not sandbox arbitrary host code. Treat implementations as trusted, with no I/O or hidden state. Bound walks so a bad graph cannot occupy a request indefinitely.

Commons needs none of this today. I’d reserve this design and implement it with the first real keyed traversal that cannot reasonably be expressed as a view plus a pure computation—not add a second implementation path to the teaching examples now.
