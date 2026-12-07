# Actions and queries

**Decided with the lead designer on 2026-12-06,** after an advisor round
(`../advisors/15-actions-queries/`: Opus 5.5, GPT-6.2 Astra, Gemini 4 Neon).

## An example

```text
concept Publishing [Item]

state
  a set of Items with
    a Status is Draft, Published, or Archived
  a set of Published Items with
    a publishedAt Time

actions
  draft (Item)
    The item becomes a draft.
    refuses AlreadyKnown when the item is already in the concept

  publish (Item) : (publishedAt: Time)
    The draft becomes published, and publishedAt is now.
    refuses NotADraft when the item is not a draft

  archive (Item)
    The published item becomes archived.
    refuses NotPublished when the item is not published

queries
  status (Item) : optional (Status)
  published () : many (Item, publishedAt: Time)
```

## Actions

- **Form:** `name (inputs) : (outputs)`. With no outputs, leave out
  `: (…)`. An action has one success shape; every other outcome is a
  refusal.
- **Names** start lowercase and are unique across the actions and queries of
  a concept.
- **Each input or output** is `name: Type` or just `Type`. A name is optional,
  as for state fields: `(Item)` means `(item: Item)`. Name a part whenever the
  type alone does not say what it is (`publishedAt: Time`, not `Time`). Two
  parts on the same side with the same name are an error (`move (Item, Item)`
  must name them: `(from: Item, to: Item)`).
- **Types:**
  - a set's member type, or a parameter (`Item`);
  - a value type (`Time`); a word used only in signatures is still a value
    type the implementation defines;
  - a classification type (`Status`), to report or choose a stage;
  - `optional X`;
  - `set of X` and `seq of X`, written with the element type and always
    named (`chosen: set of Option`), as for named collection fields.
  - Never a subset (`Published Item`): take `Item` and refuse.
  - Never a singleton's name.
- **Outputs of an action** are one shape: no `optional (…)` or `many (…)` on
  the whole output (a part may be `optional X`).
- **Creating a member:** only a set the concept owns can gain a new identity,
  through the generated accessor (`create (Title) : (Item)` adds to the
  owned set and returns the new identity). A parameter's identities come
  from outside and are never minted.

## Refusals

```text
refuses NotADraft when the item is not a draft
```

- **The code** (`NotADraft`) comes first. It is an uppercase name, like a
  classification value, unique within its action, and stable: it is the Rust
  enum variant, what a client receives, and, later, what a reaction matches.
  Two actions may use the same code.
- **The text after `when`** is prose for developers: documentation and a
  default description. It is not shown to users as is (an app maps codes to
  its own wording) and is not checked. `when …` may be left out.
- **A refusal is a normal outcome;** a fault is a bug. A refused flow leaves
  no trace (what reacting to a refusal means is decided with compositions;
  the engine should make it cheap to undo a single action).
- **Refusals carry no data for now;** data can be added later without
  changing codes (`refuses AlreadyPublished (at: Time) …`).
- **`where` is reserved** for checkable conditions later (an expression
  language over the state); a line starting with `where` is an error for now.

## Behavior text

Every other line under an action or a query is prose, like a `Rule:` line:
the engine checks signatures, refusals, and the state's promises, not
effects. Tests check effects.

## Queries

- **Form:** `name (inputs) : (outputs)` returns exactly one row;
  `: optional (outputs)` at most one; `: many (outputs)` any number. A query
  always has outputs.
- **Queries never refuse.** Absence is written `optional`:
  `status (Item) : optional (Status)` (an item never drafted has no status).
  `optional (Status)` (no row) differs from `(status: optional Status)` (one
  row whose status may be absent).
- **Written in Rust** against a read-only view of the state; they cannot
  write. `many` rows come in the order the implementation returns them.
- Generating simple queries from the state waits for the same expression
  language as `where`.

## Generated Rust

```rust
pub enum PublishRefusal { NotADraft }
pub struct PublishedRow { pub item: Item, pub published_at: values::Time }

pub trait Actions {
    fn draft(&self, tx: &mut Tx<'_>, item: Item) -> Result<(), DraftRefusal>;
    fn publish(&self, tx: &mut Tx<'_>, item: Item) -> Result<values::Time, PublishRefusal>;
    fn archive(&self, tx: &mut Tx<'_>, item: Item) -> Result<(), ArchiveRefusal>;
}

pub trait Queries {
    fn status(&self, tx: &ReadTx<'_>, item: Item) -> Option<Status>;
    fn published(&self, tx: &ReadTx<'_>) -> Vec<PublishedRow>;
}
```

- The concept's code is `impl publishing::Actions for Publishing` and the
  same for `Queries`. A missing, extra, or mistyped action or query, or an
  undeclared refusal, fails the build.
- `&self` lets a concept hold configuration or, later, a driver for an
  outside-world concept.
- An action that cannot refuse returns its output directly (no `Result`).
- A single output is the value itself; several are a generated
  `<Action>Output` struct. A query's single column is the value itself
  (`Vec<Item>`); several are a `<Query>Row` struct. The specification's names
  are kept wherever names matter (reactions, the wire).
- `set of X` and `seq of X` in signatures are `Vec<X>`.
- Faults are not in the return types: the engine records them on the flow,
  and the flow fails at commit.
- Generated names never clash with the state's: refusal enums, outputs, and
  rows get their suffixes.

## Faults never reach concept code

**Decided with the lead designer on 2026-12-07,** after an advisor round
(`../advisors/16-faults-in-concept-code/`: Opus 5.5, GPT-6.2 Astra, Gemini 4
Neon). Keeping faults out of the return types only works if no engine call
in an action makes the implementation produce a value after a fault. Only
two did; both are now total:

- **Creating a member** (`add`, `reserve`) returns the new identity. Inside
  a transaction it can only fail when an origin's 64-bit counter runs out;
  then the engine records the fault and returns an identity it never
  issued. The flow cannot commit.
- **A required singleton has a value from the start.** The app gives the
  first values when it creates the concept's state
  (`State::new(store, Initial { limits })`); reads return the value.
  A required singleton whose fields are all optional or collections starts
  empty, with no initial value. The same values will fill in a required
  singleton added to an existing store.

Every other fault is recorded and needs nothing from concept code.
Absence that is a normal outcome is written in the specification: a
refusal, or an `optional` query result. Concept code cannot make faults.

- **A required singleton that holds an identity** (one of the concept's own
  members, `a Hosted Forum`, or a parameter's) has no initial value: no
  identity exists before the app starts. The startup flow must set it (a
  `when started` reaction calls the action that does), and the commit check
  fails startup if it did not. Its read is total, as `add` is: read while
  still unset, which can happen only inside the startup flow, it records a
  fault naming the singleton ("not yet set by startup") and returns an
  identity the engine never issued. `is_set()`, generated only for these
  singletons, lets the action that sets it decide (decided 2026-12-07 after
  advisor round 23, unanimous; `../advisors/23-startup-text-identities-direct-calls/`).
  When state is saved, creating the state and its first startup flow commit
  together.

**For compositions** (decided now, built with them):

- The caller of an action gets `Faulted` when the call recorded a fault,
  whatever the implementation returned, so a reaction never mistakes a bug
  for a refusal, and never handles a fault.
- An identity of a set the concept owns, passed in as an input, is checked
  at the call boundary: one that is not a member is the caller's fault.
- Reacting to a refusal needs a savepoint per action call, so a refusal
  undoes only that call.
- Outside effects (an email, a request) happen only after commit.
