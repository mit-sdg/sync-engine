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
Publishing concept ([`concepts/examples/Publishing.concept`](concepts/examples/Publishing.concept)):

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
  draft (item: Item)
    the item becomes a draft
  publish (item: Item)
    requires a draft; it becomes published, and publishedAt is now
  archive (item: Item)
    requires a published item; it becomes archived

queries
  _status (item: Item) : (status: Status)
  _published () : many (item: Item, publishedAt: Time)
```

Reading it from the top:

- `[Item]` says the items come from outside the concept.
- The **principle** is a short story of how the concept is meant to be used.
- The **state** is written in SSF (Simple State Form), a small language where
  each line declares something the concept keeps. Here: every item has a
  status, which is Draft, Published, or Archived; and the items that are
  published also have the time they were published.
- The **actions** and **queries** list what the concept does and answers.

## What sync-engine does with it

1. **Checks the specification.** The `state` section must make sense: for
   example, a subset must belong to a set that exists, and nothing may be
   declared twice. Mistakes are reported with their line, column, and a hint.
2. **Generates Rust from it.** The concept's code, which you write in Rust,
   must use the generated types. For example, an item cannot be marked
   Published without a published time: that would not compile. So the code
   cannot drift from the specification.
3. **Runs it.** The engine keeps every concept's state in memory. A **flow**
   is one request worked through the application: an action, and the
   reactions it sets off. Each flow runs as one transaction: it keeps all its
   changes or none. When a flow finishes, the engine checks that the state
   still keeps the promises its specification makes (for example, that a
   published item has a published time) before keeping the changes.

## Status

Early work. Nothing is published yet, and interfaces are still changing.

Built today: checking specifications, generating Rust from the `state`
section, and running flows in memory, one at a time, with the promises
checked. Not built yet: the syntax of actions and queries (they are kept as
plain text for now), reactions, running flows in parallel, saving state to
disk, and a server.

## The code

The three steps above are three crates, in this order:

- [`crates/spec`](crates/spec/README.md) does step 1. It reads a `.concept`
  file, reports mistakes, and produces the **schema**: the checked meaning of
  the `state` section.
- [`crates/codegen`](crates/codegen/README.md) does step 2. It generates the
  Rust that a concept's code must use (from the state today; from actions and
  queries once their syntax is designed).
- [`crates/engine`](crates/engine/README.md) does step 3. It keeps the state
  in memory, runs flows, and checks the promises.
- [`crates/examples-app`](crates/examples-app/README.md) is not an
  application. It is a test: it generates and compiles the Rust for the
  eleven example concepts, and runs three of them through real flows.

## Where to start reading

- [`concepts/examples/`](concepts/examples/): eleven example concept specifications.
- [`concepts/bad/`](concepts/bad/): specifications with mistakes and their expected diagnostic messages.
- [`notes/spec/01-concept-file.md`](notes/spec/01-concept-file.md): the `.concept` file format.
- [`notes/ssf/`](notes/ssf/): what SSF means.
- `notes/engine/`: design notes for the workspace:
  - [`01-parsing.md`](notes/engine/01-parsing.md)
  - [`02-checking.md`](notes/engine/02-checking.md)
  - [`03-recovery.md`](notes/engine/03-recovery.md)
  - [`04-codegen.md`](notes/engine/04-codegen.md)
  - [`05-store.md`](notes/engine/05-store.md)
- [`AGENTS.md`](AGENTS.md): code guidelines.

## Developing

Requires Rust 1.88 or later (edition 2024 and `let` chains) and a C compiler at build time (the `pest` parser pulls in a small native stack guard).

```sh
cargo test                                              # run every test
cargo clippy --all-targets                              # lint
cargo fmt                                               # format
cargo run -p codegen -- concepts/examples/Publishing.concept   # print a generated module
UPDATE_EXPECTED=1 cargo test --test messages            # refresh spec message snapshots
UPDATE_EXPECTED=1 cargo test -p codegen --test snapshots # refresh generated code snapshots
```
