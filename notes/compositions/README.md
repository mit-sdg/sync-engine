# Compositions

How an app connects its concepts. The app's header is a `.app` file; its
reactions, requests, views, and computations are `.composition` files,
compiled to Rust. Decided one piece at a time:

| # | Piece | Status |
| --- | --- | --- |
| 1 | [The application file](01-application-file.md): which concepts, and what fills their parameters | decided 2026-12-07 |
| 2 | [The composition language](02-language.md): reactions, requests, views, computations | decided 2026-12-07 |
| — | [Names, files, and crates](03-naming-and-crates.md) | decided 2026-12-07 |
| 3 | The outside world: email, timers, webhooks | next |

Already decided elsewhere and binding on these pieces
([../spec/02-actions-and-queries.md](../spec/02-actions-and-queries.md),
"Faults never reach concept code"): the caller of an action gets `Faulted`
when the call recorded a fault; an owned identity passed in is checked at the
call boundary; a savepoint per action call lets a refusal undo only that
call; outside effects happen only after commit.
