# Notes for the Rust sync-engine

A sync-engine app describes its concepts in SSF and connects them with
compositions. The build checks these files and generates Rust interfaces and
app code. Handwritten Rust implements each concept's actions and queries.

## Where things are

| Path | What it holds |
| --- | --- |
| [ssf/](ssf/) | The language for concept state. Start with the [proposal](ssf/introduction.md), then see the [reference](ssf/reference.md) and [complete examples](ssf/examples.md). |
| [spec/](spec/) | The `.concept` file format, including actions and queries. |
| [compositions/](compositions/) | The `.app` file and the requests, reactions, views, and computations in `.composition` files. |
| [engine/](engine/) | How the engine builds and runs an app. The [roadmap](engine/roadmap.md) lists what exists and what comes next. |
| [open-questions.md](open-questions.md) | Questions still open about the language, the client protocol, and the engine. |
| [writing-guide.md](writing-guide.md) | How to write documentation and notes without AI tells. |
| [Tasks app](../example-apps/tasks/README.md) | An end-to-end example with HTTP, a file journal, migrations, and drivers. |

## Conventions

- Put each topic in the matching folder and link it from that folder's README.
- Describe the design and its reasons. Show what the author writes and what
  the engine does with it.
- Record unresolved questions in [open-questions.md](open-questions.md).
- A crate README describes the crate, shows an example and its result, and
  points to its tests and design notes.
