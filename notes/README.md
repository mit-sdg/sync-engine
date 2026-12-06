# Notes for the Rust sync-engine

Start here. These notes record the design of the new Rust sync-engine as it is
decided, one piece at a time.

## Where things are

| Path | What it holds |
| --- | --- |
| [ssf/](ssf/) | The agreed design for concepts and their state (SSF), one file per topic. Start with [ssf/README.md](ssf/README.md). |
| [spec/](spec/) | The specification format: the `.concept` file. |
| [open-questions.md](open-questions.md) | Everything still undecided, with current thinking, grouped by area. |
| [engine/](engine/) | The engine roadmap, parsing decision, and code guidelines. Start with [engine/roadmap.md](engine/roadmap.md). |
| [proposals/](proposals/) | Write-ups sent, or to be sent, to others. [2026-12-ssf-email/](proposals/2026-12-ssf-email/) is the SSF proposal to Daniel and Eagon, with its attachment of example concepts. |
| [advisors/](advisors/) | Every advisory round: the brief, the answers, and the outcome. Index in [advisors/README.md](advisors/README.md). |
| [archive/](archive/) | Superseded material, kept for reference. |

## Status (2026-12-06)

- **SSF:** decided. See [ssf/README.md](ssf/README.md).
- **SSF proposal email:** drafted, not sent
  ([proposals/2026-12-ssf-email/email.md](proposals/2026-12-ssf-email/email.md)).
- **`.concept` file format:** decided ([spec/01-concept-file.md](spec/01-concept-file.md)).
- **Engine:** started. Parsing and code guidelines are decided; the `spec`
  crate (reading `.concept` files) is being built. See
  [engine/roadmap.md](engine/roadmap.md).
- **Not yet designed:** action and query syntax, compositions, the server, and the Rust interface.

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
