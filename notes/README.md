# Notes for the Rust sync-engine

Start here. These notes record the design of sync-engine as it is
decided, one piece at a time.

## Where things are

| Path | What it holds |
| --- | --- |
| [ssf/](ssf/) | The agreed design for concepts and their state (SSF): [introduction.md](ssf/introduction.md), the proposal and source of truth, and [examples.md](ssf/examples.md), its complete example concepts. |
| [spec/](spec/) | The specification format: the `.concept` file, actions, and queries. |
| [compositions/](compositions/) | How an application connects its concepts (`.sync` files), one piece at a time. Start with [compositions/README.md](compositions/README.md). |
| [open-questions.md](open-questions.md) | Everything still undecided, with current thinking, grouped by area. |
| [engine/](engine/) | The engine roadmap, parsing decision, and code guidelines. Start with [engine/roadmap.md](engine/roadmap.md). |
| [proposals/](proposals/) | Write-ups sent, or to be sent, to others. [2026-12-ssf-email/](proposals/2026-12-ssf-email/) is the SSF proposal to Daniel and Eagon, with its attachment of example concepts. |
| [advisors/](advisors/) | Every advisory round: the brief, the answers, and the outcome. Index in [advisors/README.md](advisors/README.md). |
| [archive/](archive/) | Superseded material, kept for reference. |

## Status (2026-12-07)

- **SSF:** decided. See [ssf/README.md](ssf/README.md).
- **SSF proposal email:** drafted, not sent
  ([proposals/2026-12-ssf-email/email.md](proposals/2026-12-ssf-email/email.md)).
- **`.concept` file:** decided, with actions and queries
  ([spec/](spec/)).
- **Engine:** `concept`, `codegen`, and `engine` read a concept, generate its
  Rust, and run its state in memory. See [engine/roadmap.md](engine/roadmap.md).
- **Compositions:** piece 1 (the application file) decided; reactions next
  ([compositions/](compositions/)).
- **Not yet designed:** the rest of compositions, and the server.

## Conventions

- **A new decided topic** gets its own file in the matching folder (`ssf/`,
  later `spec/`, `compositions/`, `engine/`), numbered in reading order, and a
  row in that folder's README.
- **Each topic file** gives the user side and the engine side, with examples,
  and ends with how the decision was made.
- **Undecided items** go in [open-questions.md](open-questions.md), and move
  out when decided.
- **Each crate** has a `README.md`: what it does, its status, one example
  with its output, how to run its tests, and links to its design notes.
- **A new advisory round** gets the next numbered folder in `advisors/`, a
  self-contained brief, the verbatim answers, and a row in
  [advisors/README.md](advisors/README.md).
