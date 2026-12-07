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

## Opus 5.5

## Running compositions (round 22): review of `06-running-compositions.md`

**Verdict: NOT HAPPY.** M1–M4 below are small and local; with them fixed, I'm happy. The overall shape is right and buildable: static dispatch, one generated function per action that does the member check, the savepoint, the call and the reactions, plus views as functions and a registry only at the transport. The four must-changes are places where the note, as written, doesn't compile, can't do what it promises, or contradicts a decision.

### Must change

**M1. Decoding an identity needs context.** `decode(&Value) -> Result<Self, BadInput>` can't reject a wrong-kind identity. The kind is the identity's origin, origins are assigned when the store is created, and `as` instances share a Rust type but not an origin. A parameter filled by several types (`Target = Posting.Post or Commenting.Comment`) needs a set of allowed origins. Also, `Ref` contains a per-process `namespace`, which must never reach the wire.

```rust
pub trait Wire: Sized {
    fn encode(&self, cx: &WireCx) -> Value;
    fn decode(value: &Value, cx: &WireCx) -> Result<Self, BadInput>;
}
// WireCx maps each stable origin name ("Topics.Categories") to its origin
// number, and back; an identity encodes as "<origin>-<number>".
```

Encoding by origin name rather than number keeps wire identities stable across restarts. That is the same stable origin record the store note already requires for persistence.

**M2. `Concepts { …, computations: Computations }` uses a trait as a field type.** That doesn't compile. Either follow the same convention as concepts (`crate::Computing` implements `Computations`, and views written in code likewise), or make `App<C: Computations>` generic. I'd use the convention, for consistency with question 1.

**M3. What AfterRunning stores for each run can't be a parameter or a fixed type.** Each pending run carries its own reaction's trigger values, which differ per reaction. Concept parameters are identities only (round 18), and a spec written once inside the engine can't name app types. So generate the run's type per app, as a value type in the app's `values` module:

```rust
pub enum AfterRun { NotificationQueuesEmail { recipient: User, at: Time, notification: Notification }, … }
// AfterRunning: a seq of Runs with an AfterRun value, a Status is Pending or Failed, and a trace id when failed
```

- **Make it a seq.** Runs execute in the order of their triggering calls, so a set doesn't fit.
- **Delete a run when it's done.** Keeping `Done` rows grows the state forever; only failed runs need to stay, for their trace ids.

**M4. The flow tree can't sit in `OUT_DIR` if it's to be "diffed in review".** Build scripts shouldn't write outside `OUT_DIR`, and `OUT_DIR` isn't tracked. Produce it the way snapshots are produced: `cargo run -p codegen -- flow-tree app/`, plus a test that fails when the tracked `app/flow-tree.txt` is stale (`UPDATE_EXPECTED=1` refreshes it). That's the pattern the repo already uses.

### Should change

- **Requesting with no state:** drop it. A concept with no state and no actions is a hook for a feature nobody has designed, and guideline 17 rules that out. Add it when it holds something real, such as idempotency keys.
- **Who runs `after` runs, and with what time.** Say it explicitly. Have `app.drain_after(now, seed) -> Vec<AfterOutcome>` called by the transport after it sends the answer. The fixture harness calls it explicitly, so tests stay deterministic, and runs never add latency to a request.
- **Secure randomness at the request boundary.** Session tokens must come from a secure source (decided), but `delete_post(now, seed, input)` passes only a replayable seed. Add an entropy argument, or an entropy source given to `App::new`. Tests pass fixed bytes; production passes OS randomness. Guideline 14 (no input or output in the core) still holds.
- **Engine APIs the generated code needs.** They're small, but they should be named in the note:
  - `flow.savepoint() -> Mark` and `flow.undo_to(mark)`: replay the undo log down to the mark. The "touched" set doesn't need to shrink, since checking extra rows is harmless.
  - `flow.faulted() -> bool`, so an action-call function stops at the first fault instead of running more reactions.
  - `State::tx(&self, …)` instead of `&'a mut self`. `Tx` only holds `&State` anyway, and `&mut` makes the generated context fight the borrow checker once reactions recurse into other concepts.
- **The action-call function's signature.** State it, because it settles the borrow plan:

  ```rust
  fn posting_delete(cx: &Cx, flow: &mut Flow, post: PostId) -> Call<(), DeleteRefusal>;
  // Cx: &states, &concepts, &computations; Call::{Done(T), Refused(R), Faulted}
  ```

  `where` sections read through `&*flow` and gather owned cases (identities are `Copy`, values are cloned) into a `Vec`. Then the `then` sections run with `&mut flow`. Views return owned rows for the same reason.
- **The golden fixtures need identities and times normalized.** Commons' identities are Mongo ids and the port's are origin-number strings. The harness should map each identity to a placeholder in order of first appearance, and take times from a fixed clock, before comparing field by field. Otherwise every fixture differs on identities alone. This is the first goal, so specify it now.

### The five questions

1. **Naming convention vs. a generated trait:** use the convention. The concept traits are already generated (`posting::Actions`). A second trait adds nothing, and making `App` generic over every concept would put type parameters everywhere. A missing struct is a clear compile error naming the module. Generate a compile-time assertion that names the convention:

   ```rust
   const _: fn() = || { fn implements<T: posting::Actions + posting::Queries>() {} implements::<posting::Posting>(); };
   ```

2. **Running siblings:** the rules are right. Three additions:
   - Stop at the first recorded fault.
   - A refused action sets off nothing, so a handler's undo never has to remove `after` records.
   - Recursion depth is bounded by the depth of the acyclic graph checked at build time, while fan-out from `each` is a loop, not recursion, so the stack is safe.
3. **Built-in concepts:** yes for AfterRunning, with M3. No for Requesting, for now.
4. **Wire and decision 7:** yes, with M1. For decision 7, `Clone + Eq + Hash + Debug + Wire`, plus `Ord` where ordered, is enough. Say how `Value` holds decimals: as text, so nothing passes through a float. Also say how `null` versus an absent key reaches a value's decoder; that's the known nullable-input gap.
5. **The flow tree:** yes, as a tracked snapshot (M4). Make it deterministic in declaration and name order, so a diff shows only real changes.

## Round 2 (confirmation)

### Gemini 4 Neon

Every round-1 blocker is cleanly resolved:

- `crate::Computing` (with compile-time convention assertions), `App::start` with injectable entropy, and `State::tx(&self, …)` make the generated Rust compile cleanly without borrow-checker friction.
- `Call::{Done, Refused, Aborted, Faulted}`, undo-log savepoints, `flow.faulted()`, undo-range sibling conflict checks in debug/tests, and `: (…)` query wrappers returning `Result<_, NotFound>` match v12's semantics exactly.
- Per-app typed `AfterRun` in a store seq, no stored `Requesting`, `&WireCx` with stable origin names, ordered objects, decimals-as-text, and `flow-tree.txt` via `UPDATE_EXPECTED=1` are all right-sized and Cargo-idiomatic.

### Must change

None. (One minor implementation reminder: when an `after` run fails, its failure-recording commit must also remove that entry from the pending seq so the next `run_after` cannot pick it up again.)

### Verdict: **HAPPY**

Ready to build the first acceptance slice and the forum.

### Opus 5.5

**Verdict: HAPPY.** Nothing must still change. All four of my must-change items and every should-change item are resolved:
- `Wire` now takes a context and encodes stable origin names.
- Computations use `crate::Computing`.
- The per-app `AfterRun` payload sits in a seq, done runs are deleted, failed runs are kept with their trace ids, and stored runs carry a stable identifier and payload version.
- The flow tree is a tracked snapshot.
- Requesting has no stored state.
- `run_after`, the entropy source, the engine additions, the `Call` signature and the fixture placeholders are all in.

`Aborted` as a fourth result is a good addition: it keeps a reaction's `fail` out of reach of a handler.

Three nits:
- **Renaming breaks wire identities.** `"Topics.Categories/17"` puts the instance name on the wire, but the store note says origins are "stable across renames". Say that the name recorded when an origin is first used stays its wire name (a later rename keeps the old one as an alias). Otherwise renaming an `as` instance silently breaks every identity clients have stored. At least list such renames in the flow-tree diff.
- **Times in fixtures.** Commons' recorded answers contain real timestamps. Either feed each fixture's recorded `now` into the request, or replace times with placeholders the way identities are. A fixed clock alone won't match them.
- **Placeholder order.** Numbering identities by first appearance assumes both sides list rows in the same order. Where commons' order comes from Mongo's natural order and isn't promised, compare those lists as sets, or every unordered list will show as a mismatch.

### GPT-6.2 Astra

No further design change is needed. The revised plan resolves my three blockers: `Refused` and `Aborted` cannot be caught interchangeably; `undo_to` restores a refused call’s writes without reusing identities or clearing a fault; and recording a parent’s `after` runs before descending preserves trigger order. `commit error` also takes the right path through promise checking.

One implementation detail deserves an acceptance test: have a reaction refuse without recording an engine fault. An outer handler for the same code must **not** catch it. The dispatcher must roll back the whole flow and preserve the refusing action, code, and reaction path for the internal trace. `flow.faulted()` detects store faults; it cannot supply that diagnostic for a fault created by the dispatcher.

**Verdict: HAPPY**
