# Task: no fault makes concept code produce a value

Decided: `notes/spec/02-actions-and-queries.md`, section "Faults never reach
concept code" (read it closely; it is the specification of this task), and
the last bullet of "Engine details" in `notes/engine/05-store.md`. Also read
`AGENTS.md` and `crates/engine/README.md`, and print a generated module
(`cargo run -p codegen -- concepts/examples/Sessioning.concept`).

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/engine`, `crates/codegen`,
`crates/examples-app`, their READMEs, the snapshots, and the two example
concepts named below; not `crates/spec`.

## Why

Today two engine calls return `Result<_, Fault>` to concept code, and an
action that cannot refuse has to make up a value when they fail. Flagging's
`flag` returns its `AlreadyOpen` refusal for a failed `add`; Sessioning's
`start` returns `Token::default()`; Flagging's `flag_details` returns a
fallback row. After this task, concept code never handles a fault and never
makes up a value.

## Engine and generated code

1. **Creating a member is total.** `add(row) -> XId` and `reserve() -> XId`.
   When allocation fails (an origin's counter runs out; wrong store and
   not-owned are unreachable through generated code but stay defended),
   record the fault on the flow and return an identity that was never
   issued (for example number 0 of the table's origin). Reading it gives
   `None`; writing to it records `MissingMember`; the flow cannot commit.
   No identity that was never issued may be accepted by a later flow as a
   member.
2. **Required singletons have a value from the start.** Generate
   `pub struct Initial { pub limits: Limits, … }` with one field per required
   singleton that needs a value, and `State::new(store, initial: Initial)`
   for those concepts; concepts without one keep `State::new(store)`. The
   value is written when the state is created. A required singleton whose
   fields are all optional or collections starts with its empty row, as
   today, and is not in `Initial`. Reads return the view directly on `Tx`
   and `ReadTx` (`get() -> LimitsView<'_>`): no `Option` or `Result` on the
   read path, no panics, no placeholder value. Remove `try_get` and the
   startup-only distinction for singletons.
3. **A required singleton that is one of the concept's own members** (a
   required singleton subset, `a Root Task` in the `StoreChecks` fixture):
   `get() -> Option<TaskId>` on `Tx` and `ReadTx`, recording nothing; a
   missing one still fails the flow at commit.
4. **Concept code cannot make a fault.** Nothing outside the engine can
   construct a `Fault` (engine-only constructors; fields readable but the
   struct not constructible by literal, for example `#[non_exhaustive]`).
   Concept code gets only `Tx`/`ReadTx` and handles, none of which can record
   an arbitrary fault.
5. **Remove what becomes unreachable:** fault kinds, startup hooks, checks,
   and generated methods that only served the removed paths. Keep the
   startup flow itself (apps seed members there) and the commit checks.

## The example concepts

- `concepts/examples/Flagging.concept`:
  - `flagDetails (Flag) : optional (Target, Stage)`;
  - under `uphold (Flag)` and `dismiss (Flag, Explanation)`:
    `refuses NotOpen when the flag is not open`.
- `concepts/examples/Sessioning.concept`, under `refresh (Token) : (Token)`:
  `refuses UnknownToken when no session has the token` and
  `refuses Expired when the session has expired`.

They must still read with no diagnostics.

## The example app

- Flagging: `pub struct Flagging;` (no fallback row); `flag` returns the
  new identity from `add` directly; `uphold` and `dismiss` refuse `NotOpen`
  unless the flag is open.
- Sessioning: a token is a fixture value made from `tx.random()` (no
  counter that can overflow); `start` reads the limits and reserves
  directly; `refresh` refuses an unknown or expired token; the principle
  test passes the limits through `Initial`.
- No implementation in `examples-app` makes up a value (no `default()` or
  fallback outputs on a failure path).

## Tests

- Engine: allocation after the counter runs out records `IdentityExhausted`,
  returns an identity that reads `None`, and the flow fails (an in-crate
  test may set the counter).
- A required singleton is readable in the first normal flow with its initial
  value; `set` replaces it; a failed flow restores it.
- A required singleton subset reads `None` when unset, and the flow fails at
  commit.
- Principle tests for the new refusals: upholding a dismissed flag is
  `NotOpen`; refreshing an unknown token is `UnknownToken`; refreshing after
  expiry is `Expired`.
- A compile-fail doc test: code outside the engine cannot construct a
  `Fault`.
- Snapshots regenerated and reviewed.

## Rules of the road

Follow `AGENTS.md` (few, short comments). No new dependencies. No `unsafe`.
No `unwrap`, `expect`, or `panic` in library code. Use `~/.cargo/bin/cargo`.
Do not commit, push, or edit `notes/`. Put scratch under `/tmp/` and delete
it when done.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D warnings`,
`fmt --check`, and `cargo doc --workspace --no-deps` pass with no warnings.

## Report back

Line counts of `crates/engine/src` and `crates/codegen/src` (excluding
tests; before: about 2,021 and 2,494) and of the snapshots, before and
after; the generated Sessioning `Initial`, `State::new`, and `Limits`
accessors; the Flagging and Sessioning implementations in full; every
removed fault kind or method; judgment calls.
