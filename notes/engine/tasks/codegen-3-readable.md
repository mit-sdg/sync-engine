# Task: make the generated code and the engine readable

Read `AGENTS.md`, `notes/engine/04-codegen.md`, `notes/engine/05-store.md`,
and `crates/codegen/README.md`, `crates/engine/README.md`. Then print a
generated module (`cargo run -p codegen -- concepts/examples/Sessioning.concept`)
and read it.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Change `crates/codegen`, `crates/engine`,
`crates/examples-app`, and the generated-code snapshots; not `crates/spec`.

## The goal

The generated module for a concept must read like code a careful person
wrote by hand: every line says something about **that concept**. The
repeated machinery moves into a few small, named engine types. Behavior does
not change: the same accessors (or simpler ones, below), the same faults, the
same five promises checked at commit, the same tests passing.

## What is wrong today

- Numbered internal names: `data_0`, `data_2`, `origin_0`, `refresh_0`,
  `relations.members(flow, 0)`, `relations.find(flow, 3, …)`.
- Every setter repeats the same five lines (clone the row, change one field,
  put it back, refresh its facts, fault if missing).
- `Rows<Option<Session>>` where `Some(None)` means "reserved": an encoding the
  reader has to decode.
- Every accessor carries two lifetimes (`Tx<'a, 'store>`), so concept code
  writes `publishing::Tx<'_, '_>`.
- `__Some` / `__None` / `__Ok` aliases and fully qualified `::std::…` paths
  everywhere.
- The engine has a type named `Subject`, which collides with SSF names
  concepts use (Sessioning has a parameter `Subject`).
- `LimitsAccess::get` checks the same thing twice.

## The target shape

Roughly, for Sessioning (names and details are yours if they read better):

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Subject(engine::Ref);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SessionId(engine::Ref);

#[derive(Clone)]
pub struct Session {
    pub subject: Subject,
    pub token: values::Token,
    pub started_at: values::Time,
    pub expires_at: values::Time,
}

#[derive(Clone)]
pub struct Limits {
    pub session_lifetime: values::Duration,
}

/// Sessioning's state.
pub struct State {
    sessions: engine::Table<Session>,
    limits: engine::Single<Limits>,
}

impl engine::Row for Session {
    fn facts(&self, facts: &mut engine::Facts) {
        facts.unique(SESSIONS_UNIQUE_TOKEN, &self.token);
    }
}

const SESSIONS_UNIQUE_TOKEN: engine::Key = engine::Key::new("Sessions: unique token");

pub struct Tx<'a> { /* the state and the flow */ }

impl Tx<'_> {
    pub fn now(&self) -> u64 { … }
    pub fn random(&mut self) -> u64 { … }
    pub fn sessions(&mut self) -> Sessions<'_> { … }
    pub fn limits(&mut self) -> engine::SingleTx<'_, Limits> { … }
}

/// The Sessions set.
pub struct Sessions<'a>(engine::TableTx<'a, Session>);

impl Sessions<'_> {
    pub fn add(&mut self, session: Session) -> SessionId { … one line … }
    pub fn get(&self, id: SessionId) -> Option<SessionView<'_>> { … }
    pub fn set_token(&mut self, id: SessionId, token: values::Token) {
        self.0.update(id.0, |session| session.token = token);
    }
    pub fn find_by_token(&mut self, token: &values::Token) -> Option<SessionId> {
        self.0.find(SESSIONS_UNIQUE_TOKEN, token).map(SessionId)
    }
    …
}
```

Concretely:

1. **Generic engine pieces** (each small, plain, documented in one line):
   an owned-set table (allocation, reservation as an explicit state such as
   `Slot::Reserved` / `Slot::Filled(row)`, get, update, remove, iteration,
   unique lookup by a named key), a singleton cell (get, `try_get` only in
   startup, set, clear for optional ones), and the existing subset, pair,
   and sequence blocks, all doing their own fact refresh and faults. One
   small trait, `Row`, through which a generated row type lists its facts
   (references, unique keys, memberships); this is the "small trait that
   removes real duplication" that guideline 1 allows.
2. **Named keys, not numbers:** each index or unique key is a generated
   constant named after its declaration.
3. **One lifetime:** `Tx<'a>` (concept code writes `publishing::Tx<'_>`).
   One way: the flow owns the store's data while it runs (moved out of the
   store and back when the flow ends), so `Flow` has no lifetime parameter.
4. **Plain names:** normal `Option`, `Some`, `Ok` in generated code (the file
   is included in the concept's module, next to `values`; no aliases), short
   paths (`engine::…`).
5. **No engine name that an SSF concept might use:** rename `engine::Subject`
   and anything like it (for example to `RowRef`).
6. **Setters as one-liners** through the table's `update`; read views stay
   (field getters, one line each), as decided in `05-store.md`.
7. **`codegen` itself:** with the engine doing the work, emit each kind of
   item with small, plain functions; shorten or remove the long template
   strings.

## Done means

- `~/.cargo/bin/cargo test --workspace`, `clippy --all-targets`, `fmt --check`
  pass with no warnings; snapshots regenerated and reviewed; the
  `examples-app` principle tests pass with only the signature and lifetime
  changes concept code needs.
- The generated Sessioning module is about half its size today or less; no
  numbered names anywhere in generated code.
- Few, short comments (guideline 8).

## Rules of the road

Follow `AGENTS.md`. No new dependencies. No threads. No `unsafe`. No
`unwrap`, `expect`, or `panic` in library code. Use `~/.cargo/bin/cargo`. Do
not commit, push, or edit `notes/`.

## Report back

Line counts of `crates/codegen`, `crates/engine`, and the generated
snapshots before (about 2,680, 1,360, and 2,000) and after; the new generated
Sessioning module in full; judgment calls.
