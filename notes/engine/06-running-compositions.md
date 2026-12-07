# Running compositions (draft, for the board)

How a checked app (`.app`) and its compositions (`.composition`) become Rust
and run on the engine. The language is decided
(`../compositions/02-language.md`); this note proposes the implementation.
Draft until the board and the lead designer agree.

## What the build produces

The build script (decided: codegen through a build script, one module per
concept) reads every `.concept`, the `.app` file, and every `.composition`,
and writes, besides each concept's module (as today):

1. **`app.rs`**, included into the application crate:
   - `pub struct Concepts { pub posting: posting::Posting, pub topics:
     categorizing::Categorizing, …, pub computations: Computations }`: one
     field per instance in the `.app` file. By convention each concept module
     defines the implementing struct named after the concept (`posting::Posting`
     implements `posting::Actions` and `posting::Queries`); an instance made
     with `as` uses the same struct, with its own state. The application
     constructs `Concepts` (implementations may hold configuration).
   - `pub struct App { store, states (one per instance), concepts: Concepts }`
     with `App::new(initial values, Concepts) -> Result<App, Fault>` and
     `App::start(now, seed)` (runs the startup flow and `when started`
     reactions).
   - One method per request: `app.delete_post(now, seed, DeletePostInput) ->
     Answer<DeletePostAnswer, DeletePostError>`, where `Answer` is answered,
     failed with a code, or faulted with a trace id. One flow per call.
   - One function per view (`views::home_feed(&reads, …) -> Vec<HomeFeedRow>`),
     usable from requests, reactions, and tests.
   - `pub trait Computations` (one method per declared computation), and a
     trait for views written in code.
   - A request registry for transports: each request's name, address, input
     and answer shapes, and a function that decodes wire input, runs the
     request, and encodes the answer (section "Wire").
2. **The flow tree**, a text file per app (every request: what it can set
   off, in order; refusals that would fault; error codes; unchecked client
   identities; `after` runs), written next to the generated code and diffed in
   review.

Static dispatch throughout: generated code calls the concept structs
directly; no trait objects, no lookups by name at run time except in the
transport registry.

## Calling an action

Every action call in generated code goes through one generated function per
action, which:

1. checks each input that is a member of the action's own concept's sets, and
   refuses with the generated `<Part>NotFound` for a non-member (decided);
2. marks a savepoint in the flow's undo log;
3. calls the implementation;
4. on a refusal: undoes to the savepoint and returns `Refused(code)`; on a
   recorded fault: returns `Faulted`; on success: runs the action's `when`
   reactions (all `where` sections first, against the state right after the
   action; then their `then` sections in name order, depth first), records
   its `after` runs, and returns the output.

The caller turns these into the language's meaning: in a request, a refusal
answers its code unless a handler says otherwise; in a reaction, an unhandled
refusal is a fault. Savepoints are marks in the existing undo log, so
`ignore` costs nothing extra.

## `after` runs and startup: built-in concepts

The engine's own runtime state is written as concepts, with `.concept`
specifications inside the engine (decided: crates as concepts):

- **AfterRunning:** each pending `after` run (which reaction, its trigger's
  inputs and outputs) with `a Status is Pending, Done, or Failed` and a trace
  id when failed. Recorded in the triggering flow; the engine runs pending
  runs after commit, each in its own flow, marking it done or failed. With
  persistence, recovery reruns what is still pending.
- **Requesting:** the model behind `request` (a request arrives, an answer
  leaves). It needs no stored state now; it is the hook transports attach to.

## Wire

Transports (HTTP, a command line, tests replaying commons' fixtures) need to
turn input into typed values and answers back. Proposal, with no new
dependency in the engine:

- `engine::wire::Value`: a small tree (null, bool, integer, decimal, string,
  list, object).
- A `Wire` trait: `encode(&self) -> Value` and `decode(&Value) -> Result<Self,
  BadInput>`. Generated for identities (an opaque string), classifications
  (their value names), rows, answers, and request inputs; written by the
  application for its value types (decoding normalizes, as SSF requires).
- JSON text to `Value` and back lives in the transport (the test harness may
  use `serde_json`, a justified dependency there, not in the engine).

This settles roadmap decision 7 (value types: the traits they need, and
normalized decoding) for the first version: `Clone + Eq + Hash + Debug` and
`Wire`, plus `Ord` where the language orders them.

## Questions for the board

1. Static dispatch by naming convention (`posting::Posting`) versus a
   generated trait the application implements.
2. Running sibling reactions: `where` sections first, then bodies in name
   order, depth first, inside the action-call function. Anything missing
   (reaction cycles are rejected at build time)?
3. Built-in concepts for `after` runs and Requesting, with `.concept` specs
   inside the engine.
4. The wire design and decision 7.
5. The flow tree as a build artifact.
