# Advisor round: faults that concept code has to handle

## Context

sync-engine builds applications out of **concepts**: small, independent
pieces of behavior, each with a state, actions, and queries, written in a
`.concept` specification. From each specification, Rust is generated; the
concept's Rust implementation must match it.

**Decided signatures** (generated traits):

```rust
pub enum PublishRefusal { NotADraft }

pub trait Actions {
    fn draft(&self, tx: &mut Tx<'_>, item: Item) -> Result<(), DraftRefusal>;
    fn publish(&self, tx: &mut Tx<'_>, item: Item) -> Result<values::Time, PublishRefusal>;
    fn start(&self, tx: &mut Tx<'_>, subject: Subject) -> values::Token; // cannot refuse
}
pub trait Queries {
    fn status(&self, tx: &ReadTx<'_>, item: Item) -> Option<Status>;
}
```

- A **refusal** is a declared, normal outcome (`refuses NotADraft when the
  item is not a draft` in the specification). An action with no declared
  refusals returns its output directly, with no `Result`.
- A **fault** is a bug: a broken promise or a misuse. Decided: "faults are
  not in the return types: the engine records them on the flow, and the flow
  fails at commit (everything rolls back)".
- A **flow** is one transaction. The store first runs a **startup** flow
  (where the app sets initial state); normal flows run only after startup
  committed. At every commit the engine checks the state's promises: members
  exist, required fields and required singletons are present, subset-typed
  fields hold members, containment, uniqueness.
- `State::tx(&mut flow) -> Result<Tx, Fault>` and
  `State::read_tx(&flow) -> Result<ReadTx, Fault>` check, at the boundary,
  that the flow belongs to the store the state was created in. Concept code
  only ever gets a `Tx` or `ReadTx`. `ReadTx` is read-only and cannot record
  faults.

## What concept code sees (generated, for a set `Sessions` and a required singleton `Limits`)

```rust
impl Tx<'_> { fn now(&self) -> Time; fn random(&mut self) -> u64;
              fn sessions(&mut self) -> SessionsTx<'_>; fn limits(&mut self) -> LimitsTx<'_>; }
impl SessionsTx<'_> {
    fn add(&mut self, row: Session) -> Result<SessionId, Fault>;   // new identity
    fn reserve(&mut self) -> Result<SessionId, Fault>;             // identity now, row later
    fn fill(&mut self, id: SessionId, row: Session);
    fn get(&self, id: SessionId) -> Option<SessionView<'_>>;
    fn contains(&self, id: SessionId) -> bool;
    fn iter(&self) -> impl Iterator<Item = SessionId>;
    fn remove(&mut self, id: SessionId) -> bool;
    fn set_token(&mut self, id: SessionId, value: Token);         // one setter per field
    fn find_by_token(&mut self, token: &Token) -> Option<SessionId>; // per `unique`
}
impl LimitsTx<'_> {
    fn get(&mut self) -> Result<LimitsView<'_>, Fault>;  // required singleton
    fn try_get(&mut self) -> Option<LimitsView<'_>>;     // startup only
    fn set(&mut self, row: Limits);
}
```

Plus handles for set, seq, and pair fields of a row (`append`, `remove`,
`contains`, `iter`, `get`, `find_pair`), subset iterators (`published()`),
and the same reads on `ReadTx` (`LimitsRead::get` returns `Option`).

## Every fault the engine raises, and what the call returns

| Fault | Raised by | Concept code gets |
|---|---|---|
| `WrongStore` | `State::tx`/`read_tx`; `add`/`reserve` when the identity origin belongs to another store | an `Err` at the boundary / `Err` |
| `IdentityExhausted` | `add`/`reserve` when a store's 64-bit identity counter runs out | `Err` |
| `NoReservation` | `fill` without a reservation; `add`/`reserve` on a table the concept does not own | nothing (recorded) / `Err` |
| `MissingSingleton` | required singleton `get` when unset (startup before `set`, or after the app forgot it); a field handle on an unset singleton | `Err` / nothing |
| `MissingMember` | a setter, `update`, or a collection edit on an identity that is not a member | nothing (recorded); collection edits return `false`/`None` |
| `AmbiguousLookup` | a unique lookup finding two members mid-flow | `Some(first)` (recorded) |
| `StartupOnly` | `try_get` outside startup | `None` (recorded) |
| `StartupRequired` | running a normal flow before startup committed | `Err` at the app boundary |
| `Promise(..)` | commit | the flow fails |

## What went wrong in the example implementations

```rust
// Flagging: `flag (Reporter, Target, Reason) : (Flag)` refuses only AlreadyOpen.
flags.add(Flag { reporter, target, reason, stage: FlagStage::Open })
    .map_err(|_| FlagRefusal::AlreadyOpen) // a fault returned as a wrong refusal

// Sessioning: `start (Subject) : (Token)` cannot refuse.
let Ok(limits) = tx.limits().get() else { return Token::default(); }; // made-up value
let Ok(id) = sessions.reserve() else { return Token::default(); };

// Flagging: `flagDetails (Flag) : (Target, Stage)` is an exactly-one query;
// for an unknown flag the implementation returns a fallback row from config.
```

Any action that creates a member and cannot refuse (`create (Title) :
(Item)`) has no clean way to handle `add`'s `Err`.

## Questions

1. **Is the inventory right?** Which faults can concept code actually meet
   inside a `Tx` today, and which of them force it to produce a value
   (rather than being recorded silently)? Are allocation (`add`/`reserve`)
   and required singleton reads the main ones? What about a related case
   that is not a fault today: an action or exactly-one query that is given
   an identity that is not a member and must read its fields to produce an
   output.
2. **Can each be fixed on the Rust side,** so concept code never has to
   handle it: made unreachable by construction, made total, or moved to the
   app boundary or startup? Give the concrete API shape (signatures) and
   what it costs (for example: what `add` returns when identities run out;
   how a required singleton could always have a value; whether a missing
   input identity should be a declared refusal, a fault, or something else).
3. **What is left** that cannot be removed this way, and therefore: keep
   the decided signatures (faults never in return types), or put faults in
   every action's return type so `?` stops an action (for example
   `Result<T, Fault>` for actions that cannot refuse, and
   `Result<T, Stop<PublishRefusal>>` with `Stop::{Refused, Faulted}`)? Or
   something better?

## What to send back

Your answer to 1–3, concrete and short (signatures over prose), and the
risks you see, especially for later work: compositions (a reaction calls an
action in another concept, and may react to its refusal), persistence, and
concepts that drive the outside world. Under about 700 words.
