# Actions and queries

Actions and queries name the calls a concept offers. The specification
gives their inputs, outputs, and behavior. Rust implements the behavior
against generated state accessors.

## An example

This excerpt uses the `Publishing [Item]` concept from
[The concept file](01-concept-file.md).

```text
actions
  draft(Item)
    The item becomes a draft.
    refuses AlreadyKnown when the item is already in the concept

  publish(Item) : (publishedAt: Time)
    The draft becomes published.
    refuses NotADraft when the item is not a draft

  archive(Item)
    The published item becomes archived.
    refuses NotPublished when the item is not published

queries
  status(Item) : optional (Status)
  published() : many (Item, publishedAt: Time)
```

## Signatures

Action and query names start with a lowercase letter and are unique within
the concept. Each input or output part is `name: Type` or just `Type`.
`(Item)` gives the part the name `item`. Parts on each side of the
signature have distinct names. For two items write
`move(from: Item, to: Item)`.

A part can use a set's member type, a parameter, a classification, or a
value type. A value type used only in signatures still needs a Rust
definition. A part can be `optional X`, `set of X`, or `seq of X`.
Collection parts need names, as in `chosen: set of Option`. For members
of a subset, use the base member type and check the subset in the
implementation. Singleton names cannot be part types.

## Actions

An action has one success shape, `name(inputs) : (outputs)`. Leave out
`: (outputs)` when there are no outputs. An output part can be optional.
Only a set or seq the concept owns can issue new identities. Use its
generated `add` or `reserve` accessor. Parameter identities come from
the app's bindings.

### Refusals

```text
refuses NotADraft when the item is not a draft
```

A refusal code starts with an uppercase letter and is unique within its
action. Different actions can use the same code. It names the generated
Rust variant and is the code callers can receive or match. A refusal
carries the code alone.

The optional text after `when` describes the refusal for developers and
appears as a doc comment on the generated variant. The implementation
decides when to return it. A refusal undoes that action's writes. The
caller decides whether the flow continues.

## Queries

A query reads state through a read-only transaction. Its implementation
supplies the order of rows in a `many` result.

| Result | Meaning |
| --- | --- |
| `: (fields)` | Exactly one row |
| `: optional (fields)` | Zero or one row |
| `: many (fields)` | Zero or more rows |

A query needs at least one output part and has no declared refusals.
`optional (Status)` describes a row that may be missing.
`(status: optional Status)` describes a required row with an optional
field. Exactly one row is right when every output follows from the inputs'
rows and required state; anything that may be missing is an optional field,
or the query is `optional`.

An input that names a member of the concept's own set or seq arrives as that
member's row, a view with `id()`. Generated code looks the member up before
the call, in parameter order; one that doesn't exist answers `<Part>NotFound`
for an exactly-one query, or no rows for an `optional` or `many` query,
without the query running. An optional member input arrives as an `Option` of
the view. Another concept's identities, collections of members, and action
inputs stay identities: an action can remove the member it was given. See
[Members checked at the call](../compositions/02-language.md#5-requests).

## Behavior text

Indented text below a signature describes the action or query. The reader
checks signatures and refusal declarations. Tests check that the Rust
implementation follows the behavior text. `where` is reserved in behavior
text.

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

The concept implements the generated `Actions` and `Queries` traits.
Rust checks that the implementation matches the signatures and uses only
declared refusal variants. The receiver can hold configuration.

An action with no declared refusals returns its output directly. For one
output part, an action or query returns the value itself. Several parts
give a generated `<Action>Output` or `<Query>Row` struct. Composition and
wire shapes use the specification's part names. In signatures, optional
parts are `Option<X>` and `set of X` and `seq of X` are `Vec<X>`.

## Faults never reach concept code

Generated concept methods return normal results and declared refusals.
The flow records faults. The caller of an action gets `Faulted` if the
implementation records a fault, regardless of what it returned. A fault
during execution rolls back the flow. A declared refusal uses a savepoint
to undo just the action, so a composition can handle the refusal. An action called through
the app receives members of its own sets. A missing member is handled at
the call boundary as a generated refusal.

- `add` and `reserve` return an identity. When allocation fails, such as
  when the issuing set's counter is exhausted, the flow records the fault
  and the accessor returns an unissued identity.
- The app supplies required singleton rows through
  `State::new(store, Initial { limits })` where initial values are needed.
  A required singleton whose fields are all optional or collections starts
  with absent optional fields and empty collections.
- A required singleton that names an identity starts unset in an empty
  store. A startup reaction supplies its member, and the commit check
  requires it to be set. `is_set()` lets the action that initializes it
  check whether it already has a member. A read while unset records a fault
  naming the singleton and returns an unissued identity. A fresh durable
  store commits its initial state with startup.

Outside effects are carried out by drivers after commit. See
[Effects and drivers](../engine/10-effects-and-drivers.md).
