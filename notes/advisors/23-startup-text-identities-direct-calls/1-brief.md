# Advisory round 23: three gaps the forum port found

You are one of three independent advisors on a Rust engine for concept design
(the "sync-engine"). Answer from this brief alone; it holds everything you
need. Answer only; do not edit files.

## Background (short)

- An app is a set of **concepts**, each fully independent: its own state
  (written in SSF, a structural notation), actions, and queries, written in
  a `.concept` file. From it, code generation makes Rust: state accessors on
  a transaction handle `tx`, and `Actions`/`Queries` traits that a
  hand-written struct implements. A concept never knows about other concepts
  or about the app around it. Identities of another concept arrive as
  **parameters** (`Linking [Source, Target]`), bound by the app file.
- **Compositions** (`.composition` files) connect concepts: `request`s
  (a client's call, at an address), `reaction`s (`when` an action happens,
  `where` facts hold, `then` steps), `view`s (declarative reads), and
  `computation`s: pure functions written in Rust and called by name, "no
  state, no actions, never missing; they may use fixed configuration the
  application gives them at startup". Generated `app.rs` compiles them.
- **Identities** are numbers with an origin (one per set, such as
  `Posting.Posts`). On the wire they are text with a stable origin name:
  `"Posting.Posts/17"`. A `WireCx` maps origin names to the store's origins
  and back; the generated `App::start` builds it after creating the store.
- **Faults never reach concept code** (decided): concept code cannot build a
  fault. `add`/`reserve` are total: if identities run out, the engine records
  a fault (the flow will roll back) and hands back identity 0. Required
  singletons get their values when the state is created, through a generated
  `Initial` struct given to `App::start`.
- `App::start(initial: Initial, concepts: Concepts, now, seed, entropy)`
  creates the store, each concept's state, the `WireCx`, then runs the
  startup flow (`when started` reactions). `Concepts` holds the concept
  structs (and `computing: crate::Computing`), built by the caller before
  start.
- Each request is a generated `App` method returning a `Reply`; a registry
  maps addresses to them for transports. Calling an action from a
  composition goes through a generated per-instance function (member checks
  on inputs, savepoint, the concept's code, then the `when` reactions it sets
  off). These functions are private.

## Gap 1: a required singleton that is one of the concept's own members

```
concept Hosting
state
  a set of Forums
  a Hosted Forum
actions
  ensureForum()      -- creates a forum and makes it the hosted one, unless it exists
queries
  forum() : (Forum)  -- the forum established at startup
```

A reaction `when started then Hosting.ensureForum()` runs in the startup
flow. `a Hosted Forum` is required, but no `Initial` value can exist before
a forum is added, so it was left as an open question ("for now its read
returns an `Option` and a missing one fails at commit"). `forum() : (Forum)`
must answer a `Forum`, and concept code cannot fault, so the port worked
around it: `Hosting::install(&mut Store)` reserves a forum outside
`App::start` and the struct keeps it, which breaks because `App::start`
makes its own store.

Options:
- **A. Total read.** The generated `get()` for such a singleton answers the
  value; if it is unset (possible only before something sets it, that is
  within the startup flow), the engine records a fault and answers identity 0,
  exactly as `add` does when identities run out. A separate `is_set()` lets
  `ensureForum` decide. The struct holds nothing.
- **B. A reservation handle at start.** `App::start` builds `Initial` through
  a closure that may reserve the concept's own identities
  (`|start| hosting::Initial { hosted_forum: start.hosting.forums().add() }`).
- **C. Make it optional.** `an optional Hosted Forum`; `forum() : optional
  (Forum)`, and every composition handles a missing forum.

## Gap 2: turning text into an identity

Two forum concepts turn text into identities, using the app's `WireCx`
(which they cannot get before `App::start`, and which makes a concept know
how the app spells identities):

- **Linking:** `setLinksFrom(Source, Content)` parses links in a post's
  content (`[see](/posts/Posting.Posts/17)`) into `Target` identities and
  stores them; text that names no target is ignored. Reactions call it after
  a post is created or edited.
- **Authenticating:** `resolveIdentity(ref: Ref) : optional (User,
  Username)` tries "an existing identity, an exact username, then a sole
  case-blind match" (commons accepted a user id or a name in one field).

Options:
- **A. Concepts never decode identity text.** Linking gets
  `setLinks(Source, targets: seq of Target)`; the composition computes
  `targets: linkTargetsIn(content)`, a computation. Computations whose
  outputs hold identities get the app's `WireCx` (fixed startup
  configuration) as an argument the generated code passes. Authenticating
  keeps the name lookups; the "an existing identity" branch moves to the
  composition (a computation that reads an identity from text, then the
  concept's lookups).
- **B. Concepts may take the `WireCx`.** `App::start` takes a closure that
  builds `Concepts` from the `WireCx` (`|wire| Concepts { linking:
  Linking::new(wire.clone()), … }`).
- **C. A language built-in** that reads an identity of a given type from
  text, so no Rust is needed.

## Gap 3: calling a concept directly from outside a request

Commons' wire fixtures (the acceptance test) have setup steps and direct
steps that call concepts without going through a request: `register-user`
(Authenticating.register then Profiling.createProfile), and 18 steps such as
`Trashing.trash`, `Locking.lock`, `Tracking._getUnread`. In commons these
call the concept object directly; they do not set off reactions (commons'
admin bootstrap happens on login, not on this register). Seeding data,
admin tools, and tests need the same. The generated per-instance functions
are private.

Options:
- **A. A direct flow.** `app.direct(now, seed, |d| { … })` runs one flow in
  which `d.authenticating.register(…)`, `d.trashing.trash(…)`, and queries
  call the concepts' code with the generated member checks and the commit
  checks, but set off no reactions. Returns the closure's result, or the
  fault.
- **B. The same, but reactions do run** (a direct call behaves as it would in
  a composition; commons' parity then needs the harness to compensate).
- **C. Nothing generated:** the harness builds what it needs from the
  concepts' traits and the store (exposing `store` and `states`).

## What we ask

For each gap: your pick (or a better option), why, and what could go wrong
with it. Keep in mind the priorities: buildability, then performance, then
minimal, clean, readable code; concept independence; and a language that
stays as small as possible. Then one line: anything in the three that you
would decide differently from all the options given.
