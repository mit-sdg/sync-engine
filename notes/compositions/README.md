# Compositions

How an application connects its concepts, written in `.sync` files and
compiled to Rust. Decided one piece at a time:

| # | Piece | Status |
| --- | --- | --- |
| 1 | [The application file](01-application-file.md): which concepts, and what fills their parameters | decided 2026-12-07 |
| 2 | Reactions: when an action completes, read what is needed, then call actions | next |
| 3 | Requests: a client's request, its session, permission checks, and the answer | |
| 4 | Reads for clients: joining queries into one response | |
| 5 | The outside world: email, timers, webhooks | |

Already decided elsewhere and binding on these pieces
([../spec/02-actions-and-queries.md](../spec/02-actions-and-queries.md),
"Faults never reach concept code"): the caller of an action gets `Faulted`
when the call recorded a fault; an owned identity passed in is checked at the
call boundary; a savepoint per action call lets a refusal undo only that
call; outside effects happen only after commit.
