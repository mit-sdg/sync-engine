# Task: request keys

Build `notes/engine/11-request-keys.md` (read it first; it is the design):
keys on write requests, records in Requesting, replay, expiry, pruning, the
HTTP header, and `client.ts`. No temporary references. No SSF or composition
syntax changes.

## Tests that must pass

- Kill after commit, before the answer reaches the client (including during
  a paused sync): the retry gets the same answer, and exactly one row exists.
- Two identical sends at the same moment: one run, two identical answers;
  reactions and `after` runs happen once.
- A key reused with a different input or address: `RequestKeyReused`, no
  run. Refused, then retried: the retry runs. A `commit error`, then retried:
  the retry gets the recorded error with `"committed": true`.
- An expired key: `RequestKeyExpired` without running, both with its record
  present and after the record was pruned and the server restarted. Keys
  issued in the future, malformed, or too short: `RequestKeyInvalid`.
- A session-issuing request refuses a key; a read-only request ignores one;
  the journal never contains a raw key or a recorded token.
- Snapshots and recovery keep records; pruning removes expired ones in the
  change sets of keyed writes.
- `client.ts` sends a key on writes, retries a network failure with the same
  key, and accepts a caller's key.
- The forum's fixture replay still 410 of 411; persistence and crash tests
  five runs in a row.

## Measure

Single core, forum benchmark with drivers on, keyed and unkeyed writes:
requests per second at 1, 10, 50, and 100 clients, write p99, change-set
bytes per keyed write, and record bytes retained. Another worker may be
benchmarking on this machine; run benchmarks only when no other forum
benchmark is running (`pgrep -af bench`), and wait otherwise.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
dependencies without a written reason (a hash the workspace already uses is
preferred). Don't commit, push, or edit `notes/`. No legacy code. Workspace
tests, clippy with `-D warnings`, `fmt --check`, docs. If the journal's
stored schema changes, follow what `crates/persistence/FORMAT.md` requires.
Report what you built, net lines, decisions you made, and the measurements.
