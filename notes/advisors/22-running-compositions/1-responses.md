# Responses: running compositions

## GPT-6.2 Astra

**1. Static dispatch: yes; a mandatory struct name: no.** Keep the generated `Actions` and `Queries` traits. Let the application supply concrete implementation types through aliases (e.g. `type PostingImpl = posting::Posting`); generate ordinary fields and calls against those aliases. No second forwarding trait per concept is needed. `pub computations: Computations` is not a concrete field type if `Computations` is a trait; use an application-supplied `ComputationsImpl`. Allocate a distinct `State` per **instance**, and generate action wrappers per instance: two instances of the same concept can trigger different reactions.

Split the store borrow from the execution context. `store.flow(..., |flow| run(&mut runtime, flow, input))` works with disjoint fields; calling a method on all of `self` inside that closure does not. Gate requests on successful startup: today `Store::startup` delegates to `flow`.

**2. Dispatch and rollback: keep the order; specify the exits.** End the action’s `Tx` borrow, check for a sticky engine fault **before interpreting even a refusal**, then materialize owned cases for *all* sibling heads. Drop all read borrows before running the first body. Capture only used columns, in source iteration order. The debug sibling-write check needs each write attributed to its sibling branch, including descendant calls but excluding undone writes.

There are three distinct exits: **the called action refused**, **a descendant explicitly failed the flow**, and **fault**. An `on Code` handler catches only the first, even if the descendant used the same code. View helpers also need an error channel: `Result<Vec<HomeFeedRow>, ReadError>`, not just `Vec`. An exactly-one query reached through a view can fail with `<Part>NotFound`; its caller determines request error versus reaction fault.

Put savepoints inside an engine operation, not a public undo-log index. Undo the refused call’s rows and indexes; touched sets may remain conservative if commit checks read restored state. Never rewind allocated identities or erase a sticky fault. Current `Flow` exposes neither partial rollback nor fault inspection to generated code. `ignore` avoids copying the store; undoing writes still costs work. At request exit, distinguish transaction decision from client answer: `commit error E` returns **success to `Store::flow` carrying an error reply**, so promise checks still run and can supersede it.

**3. Built-ins: yes as contracts.** Lower Requesting directly to typed request methods and registry adapters; no synthetic stored request or runtime event bus. For AfterRunning, generate an app-specific payload enum with one variant per `after` reaction. The generic engine cannot name application trigger types. Reserve trigger order **on action success before descending**: if A triggers B, appending A’s pending run only after B returns reverses delivery order. Queue insertion rolls back with the flow. A successful worker commits its effects and `Done` together; on failure discard *all* effects and durably record `Failed(trace)` without clearing a fault to force a commit. Persist stable reaction identifiers and payload versions, not Rust discriminants. Keep payloads out of ordinary traces.

**4. Wire: yes to a transport-neutral boundary, not context-free identity decoding.** `Wire::decode(&Value)` suffices for normalized plain values. Identifiers need a registry for the particular app/store: decode kind and instance/set origin, reject malformed or reserved identities, **do not test membership**. Today `Ref` fields are private and runtime namespaces are process-local; define the mapping before promising portable tokens. Keep `Wire` at the boundary rather than requiring it for every internal field. Specify exact number ranges/decimal representation, absent key versus null, and canonical encoding. Keep secure session-token entropy separate from the flow’s seeded `random()`.

**5. Flow tree: yes.** Generate it from the same checked representation as the Rust, with selection and execution phases and separate `after` branches. `OUT_DIR` alone is not reviewable: provide a deterministic export and a checked-in golden diff. Distinguish possible paths from observed traces.

**First acceptance slice:** compile a generated app with two aliased instances. Replay a Commons request through the registry against its actual wire fixture; add cases for handled refusal after writes, commit-time fault overriding `commit error`, and parent/child `after` ordering. These test boundaries that a generated-source snapshot cannot.

**Verdict: NOT HAPPY** until the execution exits, engine savepoint API, and ordered outbox contract are specified.

## Gemini 4 Neon

The overall architecture—static dispatch, undo-log savepoints, zero-dependency `engine::wire::Value`, and checked-in flow trees—is solid and right-sized for getting Commons' forum running. Four concrete Rust/soundness gaps need fixing before building.

---

### Answers to Questions 1–5

**1. Static dispatch (`posting::Posting` vs. generated trait):**
Keep concrete fields (`pub posting: posting::Posting`) for concepts—it matches `codegen`'s existing `values` module convention and keeps `App` free of heavy generics. **Fix one compile bug:** `pub trait Computations` collides with a field `pub computations: Computations` (a trait is unsized). Parameterize `App<C: Computations>` (and `V: CodedViews` when present) so it compiles, stays statically dispatched, and lets tests inject fake config/secrets.

**2. Calling an action & sibling reactions:**
The two-phase model (`where` sections collect owned `Vec<Case>` under immutable `&Flow`, then drop the borrow and run `then` sections depth-first under `&mut Flow`) compiles cleanly to plain safe Rust. **One soundness bug:** the action wrapper must separate the call's own refusal from a descendant reaction's `fail Code`, or an `on Code:` handler could catch a reaction's error (violating v12 §6):
```rust
enum ActionOutcome<T, R> {
    Ok(T),
    Refused(R),         // this call's own refusal (catchable by `on Code:`)
    Aborted(FlowError), // a `when` reaction called `fail` (not catchable here)
    Faulted(Fault),     // engine fault or unhandled reaction refusal
}
```
Also missing from step 4: **v12's debug/test sibling conflict check.** Record the undo-log cursor before/after each sibling's `then` subtree; in `cfg(debug_assertions)`, diff sibling slices for conflicting field writes on the same `(table, id, field)` or add+remove of the same `(table, id)`.

**3. Built-in concepts (`AfterRunning`, `Requesting`):**
- **Drop `Requesting`:** a stateless concept adds ceremony for nothing when `app.rs` already generates typed methods and the transport registry.
- **`AfterRunning`:** keeping pending `after` runs in the same store transaction is right (gives atomic commit + future crash recovery), **but** avoid a `concept → codegen → engine` dependency cycle and avoid serializing payloads to bytes in memory. Either keep it as a small typed engine queue `AfterQueue<P>` parameterized by the app's generated `enum AfterCall { … }`, or generate it in `app.rs` against an `engine`-provided runner loop.

**4. Wire design & Decision 7:**
`engine::wire::Value` + `Wire` trait + `serde_json` only in transport/tests is the right boundary. **Two fixes:**
- **Identity decoding needs origin context.** Because `as` instances (`Topics` vs. `TaskLists`) have distinct runtime `Origin`s and union parameters (`Post or Comment`) must reject wrong kinds (`BadInput`), `Identity::decode(&Value)` cannot be stateless. Keep `Wire` for plain value types; generate identity/union encode/decode helpers in `app.rs` taking `&Origins`.
- **Golden-fixture traps:** use `Vec<(String, Value)>` (or `BTreeMap`) for `Value::Object`, never `HashMap` (deterministic output); let float/decimal decoders accept `Value::Int` (JS/JSON makes `10` and `10.0` identical); distinguish missing object keys from `Value::Null` on request inputs.

**5. Flow tree as a build artifact:**
Do **not** have `build.rs` write into the source tree (breaks read-only builds and `cargo check`). Instead, emit `pub const FLOW_TREE: &str` in `OUT_DIR` and verify it against a checked-in `flow_tree.expected` via your existing `UPDATE_EXPECTED=1 cargo test` snapshot pattern so diffs appear in code review cleanly.

---

### Other missing pieces

- **`: (…)` query boundary check:** the proposal covers action membership checks (`<Part>NotFound`), but generated wrappers for `: (…)` queries need the same owned-set check (returning `<Part>NotFound` in requests and `Fault` in reactions).
- **Secure random source:** v12 §5 requires session tokens to come from a CSPRNG separate from replayable `seed`. Add a token-random parameter/source to `Flow` (OS-backed in production, injectable in tests), not `tx.random()`.
- **Unstarted `App`:** combine `App::new` and `App::start` into `App::start(initial, concepts, now, seed) -> Result<App, Fault>` (or use a typestate) so requests cannot be called before startup commits.
- **`commit error` + `after`:** confirm explicitly that `commit error` runs any `after` reactions triggered by its committed writes.

---

### Verdict: **NOT HAPPY**

Close—fix the `Computations` trait/field collision, the 4-variant `ActionOutcome`, context-aware identity wire decoding, and the missing query-boundary / sibling-conflict / `secure_random` hooks, then build.
