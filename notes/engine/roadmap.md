# Engine roadmap

Status as of 2026-12-06: SSF is decided ([../ssf/](../ssf/)), and so is the
`.concept` file ([../spec/01-concept-file.md](../spec/01-concept-file.md)).
Parsing and code guidelines are decided; coding has started with the `spec`
crate.

## First milestone: the state engine

Build only on what is already decided: a concept's SSF state becomes typed
Rust and an in-memory store that enforces everything at commit.

- Parse a concept's state section.
- Generate typed Rust from it: row types, classification enums, singleton and
  subset accessors.
- Keep the state in memory, with transactions.
- Allocate identities with the agreed promises.
- Check the five promises at every commit.
- Run a minimal startup flow, so plain singletons get their first value.

Actions in this milestone are plain Rust functions called directly by tests:
no reactions, no HTTP, and no query language yet. Those depend on decisions
not made yet (action syntax, compositions, queries).

When it is done, every example concept in
[../proposals/2026-12-ssf-email/ssf-example-concepts.txt](../proposals/2026-12-ssf-email/ssf-example-concepts.txt)
becomes a test: featuring a draft fails, a second open flag fails, archiving
drops `publishedAt`, and so on.

## Decisions

| # | Decision | Status |
| --- | --- | --- |
| 1 | First milestone scope: the state engine above | accepted 2026-12-06 |
| 2 | The concept file format | decided: [../spec/01-concept-file.md](../spec/01-concept-file.md) |
| 3 | How `.concept` files are parsed | decided: [01-parsing.md](01-parsing.md) |
| 4 | Code guidelines | decided: [code-guidelines.md](code-guidelines.md) |
| 5 | Workspace layout | decided: one `spec` crate to start, shared `concepts/` test files at the root ([01-parsing.md](01-parsing.md)) |
| 6 | How Rust code is generated from a specification (build script, procedural macro, or runtime schema) | decided 2026-12-06: a build script, a `codegen` crate, stage fields in enum variants, one module per concept ([04-codegen.md](04-codegen.md)) |
| 7 | Value types in Rust: required traits, and enforcing normalized decoding | open |
| 8 | Storage and transactions inside the engine: layout, indexes, savepoints, snapshots | first milestone decided 2026-12-06: one writer at a time, replayable interface for parallel flows later ([05-store.md](05-store.md)) |
| 9 | Whether the checked schema is saved to a file for code generation | decided 2026-12-06: no ([04-codegen.md](04-codegen.md)) |

## Progress

- **Done (2026-12-06):** the `spec` crate reads `.concept` files: the layout
  reader, the sections, the grammar for every SSF line form, and "what was
  written" with positions. 30 tests: every rule's form, the eleven example
  concepts, expected messages for bad files, and random input that must never
  panic.
- **Done (2026-12-06): checking** ([02-checking.md](02-checking.md)). The
  `spec` crate turns what was written into a checked schema: names and
  plurals, subsets and stages, fields and classifications, uniqueness,
  containment, and near-miss warnings. Implemented by GPT-6.2 Sol workers
  from the design (briefs in [tasks/](tasks/)), steps 4 and 5 in parallel.
  83 tests.
- **Next: decision 6, generating Rust from the schema.**

## After the first milestone

The action and query syntax, then compositions, then the server. Until
compositions exist, a flow runs only what a test writes inside
`store.flow(…)`: there is no action registry and no reactions. A Rust-only
reaction API as a stepping stone was considered and deferred (2026-12-06):
the registry and reactions come with the composition language.

The earlier design draft, before the piece-by-piece restart, is kept in
[../archive/first-draft-design.md](../archive/first-draft-design.md) for
reference. Several of its engine ideas (transactions per flow, optimistic
concurrency, planning reads, write-ahead log) will come back when those pieces
are decided.
