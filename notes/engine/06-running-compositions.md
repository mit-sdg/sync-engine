# Running compositions

How a checked app (`.app`) and its compositions (`.composition`) become Rust
and run on the engine. The language is decided
(`../compositions/02-language.md`). **Decided 2026-12-07** after advisor round 22
(`../advisors/22-running-compositions/`: Opus 5.5, GPT-6.2 Astra, Gemini 4
Neon, all HAPPY with this revision).

## What the build produces

The build script reads every `.concept`, the `.app` file, and every
`.composition`, and writes, besides each concept's module (as today), an
`app.rs` included into the application crate:

- **Concept implementations by convention.** Each concept module defines the
  struct named after the concept (`posting::Posting`), implementing the
  generated `posting::Actions` and `posting::Queries`; a generated
  compile-time assertion names the convention when it is missing. The
  application's computations are `crate::Computing`, implementing the
  generated `Computations` trait (views written in code likewise). These may
  hold configuration; tests construct them with test values.
- **Instances.** Every instance in the `.app` file gets its own `State` and
  its own generated action-call functions (an `as` instance of the same
  concept can set off different reactions).
- **`App`.** `App::start(initial, Concepts, now, seed, entropy) -> Result<App,
  Fault>` builds the state and runs the startup flow (`when started`
  reactions); there is no `App` before startup has committed. One method per
  request, `app.delete_post(now, seed, input) -> Reply<Answer, Error>`, runs one
  flow; one function per view; a registry of requests for transports.
- **Entropy.** Secure randomness (session tokens) comes from an entropy source
  given to `App::start`: fixed bytes in tests, the operating system in
  production. It is separate from the flow's replayable `random()`. The core
  still does no input or output itself.
- **The flow tree** comes from the same checked model as the Rust, through
  `cargo run -p codegen -- flow-tree <app dir>`, into a tracked
  `flow-tree.txt`; a test fails when it is stale (`UPDATE_EXPECTED=1`
  refreshes it), as with the code snapshots. Deterministic: declaration and
  name order; selection and execution phases; `after` runs apart.

Static dispatch throughout: generated code calls the concept structs directly.
Names are looked up only in the transport registry.

**The shape of generated code** (decided 2026-12-07, after the third review
round of the generated app): the generator emits from the checked model and
never edits its own output. What every request, row, or call repeats lives
in the engine as plain functions; a row's or an input's wire fields are
declared once next to its struct with a narrow `macro_rules!` from the
engine. No proc-macro crate. The typed request methods and
`without_reactions` stay. Open, each a separate decision after measuring:
a wire-only build without typed request methods, pruning direct calls, and
compiling an app's concepts as their own crate (faster rebuilds after a
composition edit).

## Calling an action

One generated function per action and instance:

```rust
fn posting_delete(cx: &Cx, flow: &mut Flow, post: PostId) -> Call<(), DeleteRefusal>;
// Cx: & to every instance's State and the Concepts; Call::{Done(T), Refused(R), Aborted(Code), Faulted}
```

1. Inputs that are members of the action's own concept's sets are checked;
   a non-member refuses with the generated `<Part>NotFound`. Generated
   wrappers for `: (…)` queries check their inputs the same way.
2. `flow.savepoint()` marks the undo log.
3. The implementation runs on the instance's `Tx`; the borrow ends there.
4. If the flow has recorded a fault (`flow.faulted()`), the result is
   `Faulted`, even if the call also refused; the first fault stops the flow.
5. A refusal: `flow.undo_to(mark)` restores rows and indexes (allocated
   identities and a recorded fault are never rewound; touched rows may stay
   touched, since checking them again is harmless) and the result is
   `Refused(code)`. A refused action sets off nothing.
6. Success: the action's `after` runs are recorded first, in the order of
   successful calls; then its `when` reactions run. Every sibling's `where`
   section reads through `&*flow` and gathers owned cases (identities are
   `Copy`; values are cloned); with the read borrows dropped, their `then`
   sections run in name order, depth first. A reaction's `fail` returns
   `Aborted(code)` up the stack; an unhandled refusal inside a reaction
   becomes a fault that the dispatcher records with the refusing action, its
code, and the reaction path, for the trace. Recursion depth is bounded by the acyclic reaction graph
   checked at build time; `each` is a loop.

The four results keep the language's three exits apart: an `on Code:`
handler catches only `Refused` (this call's own refusal), never an `Aborted`
code from a reaction below, even when the codes are equal.

**Views** return owned rows and can fail: `Result<Rows, NotFound>`, since a
`: (…)` query inside them can meet a non-member; the caller decides (a
request's error code, or a fault in a reaction).

**Ending a request.** `answer` and `commit error` both commit: the flow
returns success to the engine carrying the reply, so the commit-time promise
checks still run and a broken promise turns the reply into a fault.
`commit error` also keeps the `after` runs its writes recorded. `fail`
rolls back.

**Engine additions** the generated code needs: `flow.savepoint() -> Mark`,
`flow.undo_to(Mark)`, `flow.faulted() -> bool`, and `State::tx(&self, …)`
(shared, not `&mut self`, so the generated context does not fight the
borrow checker when reactions reach into other concepts). In tests and debug
builds, each sibling's writes are attributed by undo-log ranges (excluding
undone ones) for the sibling-write check.

## Calling concepts without reactions

Setup steps, seeding, admin tools, and tests sometimes call concepts
directly, as commons' fixtures do (`register-user` registers and creates a
profile; other steps call `Trashing.trash` or `Tracking.getUnread`).
`app.without_reactions(now, seed, |d| …)` runs one flow in which
`d.<instance>.<action>(…)` and `d.<instance>.<query>(…)` call the concepts'
code with the generated member checks and savepoints, and set off no
reactions. The closure returns `Result<T, Code>`; an `Err`, a refusal it
passes on, or a fault rolls the whole flow back, and commit checks run as
usual. Each per-instance action function is split in two, the checked call
and the dispatch of its `when` reactions; compositions call both, this flow
only the first. The name says what it skips: cross-concept consistency that
reactions keep is the caller's job here. It is an in-process API, never in
the transport registry. If you want reactions, write a request (decided
2026-12-07 after advisor round 23, unanimous).

## `after` runs

Pending `after` runs are app state, so they commit or roll back with the flow
that recorded them. Their payload differs per reaction, so the build
generates it per app:

```rust
pub enum AfterRun { NotificationQueuesEmail { recipient: UserId, kind: Kind, subject: Subject, at: Time, notification: NotificationId }, … }
```

stored in a generated seq of pending runs (`a seq of AfterRuns with an
AfterRun value`, with failed runs kept apart with their trace ids). Stored
runs name their reaction by a stable identifier and payload version, never
by enum position. `app.run_after(now, seed) -> Vec<AfterOutcome>` runs
pending runs in order, each in its own flow: on success its writes and the
removal of the run commit together; on failure its writes are discarded and
the failure, with its trace id, is committed and the run leaves the pending
seq. Effects therefore happen at most
once; after a crash, a run whose outcome never committed runs again. A
transport calls `run_after` after sending its answer; the fixture harness
calls it explicitly, so tests stay deterministic.

There is no stored Requesting concept (all three advisors): requests are the
generated methods and the registry; Requesting is the model, not state.

## Wire

- `engine::wire::Value`: null, bool, integer, decimal (held as text, never
  a float), string, list, object (an ordered list of pairs, never a hash
  map). A request input distinguishes an absent key from `null`.
- `trait Wire { fn encode(&self, cx: &WireCx) -> Value; fn decode(&Value, cx:
  &WireCx) -> Result<Self, BadInput>; }`. Value types implement it (most
  ignore `cx`; decoding normalizes, as SSF requires; a decimal accepts an
  integer). Generated code implements it for identities, classifications,
  rows, answers, and inputs.
- **Identities** encode with a stable origin name and their number
  (`"Topics.Categories/17"`); `WireCx` maps stable origin names to the
  store's origins and back. The process-local namespace never reaches the
  wire. The name an origin has when first used stays its wire name: renaming
  an `as` instance keeps the old name as an alias (the flow-tree diff lists
  the rename), so identities clients have stored keep working. Decoding checks the kind (the allowed origins of a type or an `or`
  list) and rejects malformed or reserved identities, never membership.
- JSON text to `Value` and back lives in transports; the test harness may use
  `serde_json`.
- **Decision 7 (value types), first version:** `Clone + Eq + Hash + Debug +
  Wire`, plus `Ord` where the language orders them. Value types with
  one name in several concepts must be one Rust type, and a value type named
  like a built-in must be its Rust type (`Boolean` is `bool`, `Count` is
  `usize`, `Text` is `String`, `Time` is `engine::Time`); the generated app
  asserts both at compile time, naming the concepts **(decided 2026-12-07)**.

**Text into identities** (decided 2026-12-07 after advisor round 23,
unanimous). Concept code never decodes identity text: how an app spells
identities belongs to the app. Where text names identities (links in a
post's content, a user given by id or by name), a computation reads them,
and a computation whose outputs hold identities receives the app's `WireCx`
(fixed startup configuration) from the generated code; decoding through the
generated identity type checks the origin. A computation has no state, so
the composition keeps only current members before passing them on (a link
to a deleted post is dropped, not a fault). Concepts never hold a `WireCx`.
The other direction too (decided 2026-12-08, for links in notification
emails): a computation whose inputs hold identities also receives the
`WireCx`, so it can spell an identity as text.

## The fixture harness

Replays commons' wire fixtures through the registry: a fixed clock and
seed, fixed entropy, and identities mapped to placeholders by order of first
appearance (commons' Mongo ids and the port's identities both become
`uuid#1`, `uuid#2`, …) before comparing answers field by field. Times match
the fixtures' own placeholders (`<date>`). A list whose order the port does
not promise (no `order by`, a set) is compared as a multiset.

## First acceptance slice

Before the forum: a generated app with two instances of one concept; one
commons request replayed through the registry against its real fixture; a
handled refusal after writes; a commit-time fault overriding `commit error`;
parent and child `after` runs in order; and a reaction that refuses (no engine
fault) under an outer handler for the same code, which must not catch it: the
whole flow rolls back, with the trace naming the action, code, and path.
