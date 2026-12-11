# Engine

The Rust sync-engine reads concept specifications, generates the Rust
interfaces their implementations use, and runs applications by connecting
concepts through compositions. Start with the [roadmap](roadmap.md) for
the engine's scope and next work. Start with [parsing](01-parsing.md) to
follow a concept from source text to a running transaction.

The [Tasks app](../../example-apps/tasks/README.md) exercises the full
stack, including HTTP, journal recovery, migrations, and drivers.

| Topic | What it covers |
| --- | --- |
| [Parsing](01-parsing.md) | Sections, indentation, line forms, and Unicode. |
| [Checking](02-checking.md) | Name and type resolution, the schema, and diagnostics. |
| [Error recovery](03-recovery.md) | How the reader handles damaged lines and blocks. |
| [Code generation](04-codegen.md) | Generated Rust types, state access, actions, and queries. |
| [The store](05-store.md) | Transactions, identities, indexes, and state promises. |
| [Running compositions](06-running-compositions.md) | How concepts execute together in a flow. |
| [HTTP transport](07-http-transport.md) | Serving application requests over HTTP. |
| [Persistence](08-persistence.md) | The journal, snapshots, and replay. |
| [Group commit and parallel reads](09-group-commit-and-parallel-reads.md) | The writer, durability, and committed reads. |
| [Effects and drivers](10-effects-and-drivers.md) | External work and its place in the application. |
| [Request keys](11-request-keys.md) | Recognizing retries of a request. |
| [Migrations](12-migrations.md) | Loading persisted state across application changes. |
| [Background snapshots](13-background-snapshots.md) | How snapshots run while the server serves requests. |
| [Code guidelines](code-guidelines.md) | Rules for working on the engine code. |
