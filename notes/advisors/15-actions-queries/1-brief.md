# Advisor round: how actions and queries are written in a concept

Answer directly from this brief. Do not read other files, run commands, or
browse.

## Context

sync-engine builds applications out of **concepts**: small, independent
pieces of behavior, each with a purpose, a state, actions, and queries.
Concepts never refer to each other; later, a composition language connects
them with reactions ("when this action happens in one concept, call that
action in another"). Each concept is a `.concept` file, its specification:

```text
concept Publishing [Item]

purpose
  Let an item be prepared in private, made public, and later withdrawn.

principle
  Ari drafts a post; nobody else can see it. She publishes it, and it becomes
  visible, with the time it was published. Later she archives it.

state
  a set of Items with
    a Status is Draft, Published, or Archived
  a set of Published Items with
    a publishedAt Time

actions
  …   (being designed)

queries
  …   (being designed)
```

What is already decided:

- **The state** is written in SSF. Type names start uppercase (`Item`,
  `Time`, `Status`), field names lowercase (`publishedAt`). A field's name is
  optional: `a Title` is the field `title`; `a publishedAt Time` names it.
  Value types (`Time`, `Title`) are opaque; the Rust implementation defines
  them. `[Item]` is a parameter: identities from outside the concept.
- **Classifications** (`a Status is Draft, Published, or Archived`) are
  fields whose values are uppercase words and also name subsets (`Published
  Items`). Multi-word values are written joined (`InReview`).
- **Signatures may use a classification type** (`status: Status`), to report
  or choose a stage.
- **Subsets are not types in signatures:** an action takes `Item`, never
  `Published Item`; membership is a condition the action checks.
- **`Rule:` lines** in the state stay prose; the engine does not check them.
- **The engine** runs each flow (an action and what follows from it) as one
  transaction. It checks the state's promises at commit (members exist,
  required fields are present, subset-typed fields hold members, containment,
  uniqueness). A **fault** is a bug (a broken promise, a misuse); the flow
  rolls back.
- **Code generation:** from the specification, Rust is generated that the
  concept's Rust implementation must use, so the two cannot drift. For the
  state this exists: types, and a transaction handle `Tx` with accessors.
  Actions are, for now, plain Rust functions written against it.

## The proposal (the lead designer likes most of it)

```text
actions
  draft (Item)
    The item becomes a draft.

  publish (Item) : (publishedAt: Time)
    The draft becomes published, and publishedAt is now.
    refuses when the item is not a draft (NotADraft)

  archive (Item)
    The published item becomes archived.
    refuses when the item is not published (NotPublished)

queries
  status (Item) : (Status)
  published () : many (Item, publishedAt: Time)
```

1. **Actions:** `name (inputs) : (outputs)`; no `: (…)` when there are no
   outputs. Names are optional, as in SSF fields: `(Item)` means
   `(item: Item)`. Allowed types: a set's member type or a parameter, a value
   type, a classification type, `optional X`, `set of X`, `seq of X`; never a
   subset. One success shape per action; anything else is a refusal.
2. **Refusals:** each way an action says no is one line with a **message**
   (prose) and a **code**. The code is stable: the Rust enum variant, what a
   client receives, what a reaction matches on. Refusals carry no data for
   now. A refusal is a normal outcome (the flow rolls back), unlike a fault.
   Checkable conditions (`where item is Draft`, evaluated by the engine) are
   left for later: they need a small expression language over the state.
3. **Behavior text:** the other lines under an action are prose, like `Rule:`
   lines. The engine checks signatures, refusals, and the state's promises,
   not effects.
4. **Queries:** `name (inputs) : (outputs)` returns exactly one row;
   `: optional (…)` at most one; `: many (…)` any number. No underscore
   prefix (queries have their own section; names are unique across actions
   and queries). Written in Rust against a read-only view of the state.
   Generating simple queries straight from the state is left for later.
5. **Generated Rust:**

   ```rust
   pub enum PublishRefusal { NotADraft }
   pub struct Published { pub item: Item, pub published_at: values::Time }

   pub trait Actions {
       fn draft(tx: &mut Tx<'_>, item: Item);
       fn publish(tx: &mut Tx<'_>, item: Item) -> Result<values::Time, PublishRefusal>;
       fn archive(tx: &mut Tx<'_>, item: Item) -> Result<(), ArchiveRefusal>;
   }
   pub trait Queries {
       fn status(tx: &ReadTx<'_>, item: Item) -> Status;
       fn published(tx: &ReadTx<'_>) -> Vec<Published>;
   }
   ```

   The concept's code is `impl publishing::Actions for Publishing`; a
   missing, extra, or mistyped action, or an undeclared refusal, fails the
   build. A single output is the value itself; several are a generated struct.

## Open questions

A. **Implicit output names.** `publish (Item) : (Time)` would name the output
   `time` by the same rule. Allowed but discouraged when the type does not
   say what the value is? Or require a name for outputs?

B. **How a refusal is written.** Options (or better ones):

   - (1) `refuses when the item is not a draft (NotADraft)`: the lead
     designer's suggestion; parentheses already mean "an explicit name" in
     SSF (`a set of People (Person)`).
   - (2) `refuses NotADraft when the item is not a draft`: code first, codes
     line up down the page.
   - (3) `refuses notADraft: the item is not a draft`.

   And the code's casing: `NotADraft` (like a classification value and a
   Rust variant), `notADraft`, or words with spaces (`Not A Draft`, joined
   for code)?

C. Anything wrong or missing in 1–5: for example actions that create a member
   and return its identity, optional inputs, startup actions, queries that
   need parameters, how a reaction would refer to a refusal, or how a client
   sees a refusal.

## What to send back

Your recommendation for A and B, then any problems with 1–5 (concrete, with a
short example), and the risks you see. Under about 700 words.
