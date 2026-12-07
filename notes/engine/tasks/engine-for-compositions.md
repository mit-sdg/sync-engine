# Task: engine additions for running compositions

Decided: `notes/engine/06-running-compositions.md` (read it all; this task
builds its engine side: "Calling an action" (engine additions), "`after`
runs" (storage support), "Wire", and the entropy source). Also read
`AGENTS.md`, `notes/engine/05-store.md`, and `crates/engine/README.md`.

Code generation for the app comes later; this task gives it everything it
needs from the engine, tested directly.

## What to build

1. **Savepoints:** `flow.savepoint() -> Mark` and `flow.undo_to(Mark)`, as
   engine operations (the undo log stays private). Undoing restores rows,
   indexes, and memberships; it never rewinds allocated identities or erases
   a recorded fault; rows touched stay touched for the commit checks.
2. **Fault inspection:** `flow.faulted() -> bool`, and a way for generated
   code to record a dispatcher fault with a trace (the refusing action, its
   code, and the reaction path), engine-only constructors as today.
3. **Shared transactions:** `State::tx(&self, flow)` instead of
   `&mut self` (generated code and the examples follow), so one context can
   reach several instances' states while reactions run.
4. **The call result:** `Call<T, R>` with `Done(T)`, `Refused(R)`,
   `Aborted(Code)`, `Faulted`, and the request reply type: answered, failed
   with a code, committed with an error, or faulted with a trace id. A
   request's `answer` and `commit error` both return success to the flow so
   the commit checks run and can turn the reply into a fault.
5. **Entropy:** a secure randomness source given when the app starts
   (fixed bytes in tests), reachable from a transaction for tokens, separate
   from the replayable `random()`.
6. **Wire:** `engine::wire::Value` (null, bool, integer, decimal as text,
   string, list, ordered object), the `Wire` trait with a `WireCx`, and
   identity encoding by stable origin name and number (the name recorded when
   an origin is first used stays its wire name; a later name is an alias);
   decoding checks the kind (a set of allowed origins), never membership, and
   rejects malformed identities with `BadInput`. Implement `Wire` for the
   engine's own types and for the generated identities, classifications,
   and rows (codegen), with round-trip tests.
7. **Storage for `after` runs:** whatever the generated per-app pending-run
   seq needs from the engine (it is generated as ordinary state; add only
   what is missing).

## Tests

- A refused call after writes is undone by `undo_to`; identities allocated
  before it are not reused; a fault survives `undo_to`.
- A commit-time promise failure turns an answered flow into a fault.
- Wire round trips, kind rejection for an `or` list, absent key versus
  `null`, decimals from integers, deterministic object order.

## Rules

Follow `AGENTS.md`. No new dependencies in the engine. No `unsafe`. Use
`CARGO_TARGET_DIR` as instructed. Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D
warnings`, `fmt --check`, `cargo doc --workspace --no-deps` pass with no
warnings; snapshots regenerated and reviewed.

## Report back

The new engine API, line counts, and judgment calls.
