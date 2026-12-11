# sync-engine

sync-engine is a framework for building applications out of **concepts**.

## What a concept is

A concept is one piece of an application's behavior, written so that it
stands on its own. Publishing is an example: it lets someone keep an item as
a private draft, publish it, and later archive it.

A concept does not know what the rest of the application is. Publishing does
not care whether the items are blog posts or photos, or who the users are.
That is what lets the same concept be reused in another application.

Each concept has four parts:

- a **purpose**: what it is for, in a sentence or two;
- a **state**: the data it keeps (for Publishing, which items are drafts,
  which are published, and when each was published);
- **actions**: what can change that state (draft, publish, archive);
- **queries**: what can be asked about it (which items are published).

Concepts never call each other. An application connects them with
**reactions**: when an action happens in one concept, an action runs in
another. For example, when an item is published, a notification is sent.
Designing software this way is called concept design; background reading is
collected at <https://61040.github.io/fa26/resources/>.

## How a concept is written

Each concept is a `.concept` file, its **specification**. Here is the
Publishing concept ([`Publishing.concept`](fixtures/concepts/examples/Publishing.concept)):

```text
concept Publishing [Item]

purpose
  Let an item be prepared in private, made public, and later withdrawn.

principle
  Ari drafts a post; nobody else can see it. She publishes it, and it becomes
  visible, with the time it was published. Later she archives it: it is no
  longer visible, and it no longer has a published time.

state
  a set of Items with
    a Status is
      Draft, Published, or Archived

  a set of Published Items with
    a publishedAt Time

actions
  draft(Item)
    the item becomes a draft
    refuses AlreadyKnown when the item is already in the concept
  publish(Item) : (publishedAt: Time)
    the draft becomes published, and publishedAt is now
    refuses NotADraft when the item is not a draft
  archive(Item)
    the published item becomes archived
    refuses NotPublished when the item is not published

queries
  status(Item) : optional (Status)
  published() : many (Item, publishedAt: Time)
```

Reading it from the top:

- `[Item]` says the items come from outside the concept.
- The **principle** is a short story of how the concept is meant to be used.
- The **state** is written in SSF (Simple State Form), a small language where
  each line declares something the concept keeps. Here: every item has a
  status, which is Draft, Published, or Archived; and the items that are
  published also have the time they were published.
- Each **action** starts with its signature: a name, what it takes in
  parentheses, and, after a colon, what it gives back. `publish(Item) :
  (publishedAt: Time)` takes an item and gives back the time it was
  published.
- The indented lines under an action say what it does. A line starting with
  `refuses` names a way the action can say no: `NotADraft` is the code the
  rest of the application sees, and the text after `when` explains it to
  developers.
- Each **query** gives back rows: exactly one, `optional` (none or one), or
  `many`. `status(Item) : optional (Status)` has no answer for an item that
  was never drafted.

## What sync-engine does with it

1. **Checks the specification.** The `state` section must make sense: for
   example, a subset must belong to a set that exists, and nothing may be
   declared twice. Actions and queries must use types the concept knows.
   Mistakes are reported with their line, column, and a hint.
2. **Generates Rust from it.** The concept's code, which you write in Rust,
   must use the generated types. For example, an item cannot be marked
   Published without a published time: that would not compile. Each action
   and query becomes a method the code must implement, with exactly the
   declared inputs, outputs, and refusals. So the code cannot drift from the
   specification.
3. **Runs it.** The engine keeps every concept's state in memory. A **flow**
   is one request worked through the application: an action, and the
   reactions it sets off. Each flow runs as one transaction: it keeps all its
   changes or none. When a flow finishes, the engine checks that the state
   still keeps the promises its specification makes (for example, that a
   published item has a published time) before keeping the changes.

## Status

Early work. Nothing is published yet, and interfaces are still changing.

The engine checks specifications, generates Rust interfaces, and runs
transactional flows across concepts. It serves requests over HTTP with
parallel reads and stores changes in a file journal. See the
[engine roadmap](notes/engine/roadmap.md).

## The code

- [`concept`](crates/concept/README.md) reads `.concept` files, reports
  mistakes, and produces the **schema**: the checked meaning of the state,
  actions, and queries.
- [`codegen`](crates/codegen/README.md) generates Rust from the checked
  schema: types and accessors for the state, and traits for the actions and
  queries to implement.
- [`engine`](crates/engine/README.md) keeps state in memory, runs flows, and
  checks the promises.
- [`codegen-tests`](crates/codegen-tests/README.md) is a test fixture that compiles
  generated Rust for eleven example concepts and runs flows for three of them.

## Where to start reading

- [`fixtures/concepts/`](fixtures/concepts/): example concept specifications and specifications with mistakes, along with their expected diagnostics.
- [`fixtures/apps/`](fixtures/apps/) and [`fixtures/compositions/`](fixtures/compositions/): app and composition examples and test cases.
- [Tasks](example-apps/tasks/README.md) demonstrates the engine end to end. Its [app sources](example-apps/tasks/app/) include the concepts and compositions.
- [Commons on the engine](https://github.com/mit-sdg/commons/tree/rust) is available on the Commons repository's `rust` branch.
- [`notes/spec/01-concept-file.md`](notes/spec/01-concept-file.md): the `.concept` file format.
- [`notes/spec/02-actions-and-queries.md`](notes/spec/02-actions-and-queries.md): how actions, refusals, and queries are written.
- [`notes/ssf/`](notes/ssf/): what SSF means.
- `notes/engine/`: design notes for the workspace:
  - [`01-parsing.md`](notes/engine/01-parsing.md)
  - [`02-checking.md`](notes/engine/02-checking.md)
  - [`03-recovery.md`](notes/engine/03-recovery.md)
  - [`04-codegen.md`](notes/engine/04-codegen.md)
  - [`05-store.md`](notes/engine/05-store.md)
- [`AGENTS.md`](AGENTS.md): code guidelines.

## Developing

Requires Rust 1.100 and a C compiler at build time (the `pest` parser pulls in a small native stack guard).

```sh
cargo test                                              # run every test
cargo clippy --all-targets                              # lint
cargo fmt                                               # format
cargo run -p codegen -- fixtures/concepts/examples/Publishing.concept   # print a generated module
UPDATE_EXPECTED=1 cargo test -p concept --test messages  # refresh diagnostic snapshots
UPDATE_EXPECTED=1 cargo test -p codegen --test snapshots # refresh generated code snapshots
```
