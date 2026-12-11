# Names, files, and crates

| File | Contents | Reader |
| --- | --- | --- |
| `Posting.concept` | One concept's purpose, principle, state, actions, and queries | `concept` |
| `Blog.app` | An app's name, concept instances, and parameter bindings | `app` |
| `*.composition` | Reactions, requests, views, computations, and constants | `composition` |

The separate `.app` file lets a tool read an app's concept instances and
bindings on their own.

| Crate | Purpose |
| --- | --- |
| `source` | Positions, indentation, comments, and diagnostics shared by the readers |
| `concept` | Reads and checks a concept specification |
| `app` | Reads and checks an application against concept schemas |
| `composition` | Reads composition files and checks them against the application and concept schemas |
| `codegen` | Generates Rust from the checked concepts, app, and compositions |
| `engine` | Runs flows and manages state, request keys, and the queue of pending `after` runs |
| `persistence` | Stores journals and snapshots on disk |
| `transport-http` | Serves the generated request registry over HTTP and runs drivers |
| `codegen-tests` | Compiles and exercises generated code for fixture concepts and apps |

The readers exchange plain data. The build step calls the readers and
passes their checked descriptions to code generation. The request registry
exposes request addresses, input and answer shapes, and error codes to
transports. See [Requests](02-language.md#5-requests).

## Where files live

`crates/` contains the engine crates and their test infrastructure.
`fixtures/` contains shared examples and diagnostic fixtures for concepts,
apps, and compositions. Each example app is a crate under `example-apps/`.
Tasks keeps `Tasks.app`, `concepts/`, and `compositions/` together in its
[app directory](../../example-apps/tasks/app/).
