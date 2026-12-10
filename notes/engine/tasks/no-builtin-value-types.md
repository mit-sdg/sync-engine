# Task: no built-in value types

Decided by the lead designer on 2026-12-10: `Boolean`, `Count`, `Text`, and
`Time` are not built in. Each concept's implementation defines them, like any
other value type, so the proposal's "SSF has no primitive types of its own"
is true without exceptions (`notes/ssf/introduction.md`, section 1;
`notes/compositions/02-language.md`, "Value types").

Today they are built in by name: the composition checker uses `Boolean` for
conditions, `Count` for number literals and `count`, `Text` for text
literals, and `Time` for `now`, and code generation maps the four names to
`bool`, `usize`, `String`, and `engine::Time`.

## The design

The composition language never knows a value type by name. When it needs
something from a value, it asks for a capability the implementation provides
as a Rust trait in the engine:

- **A condition** (`check`, `where`, `if`, `not`, `and`, `or`): the value's type
  implements a trait such as `engine::Condition` (`fn holds(&self) -> bool`).
- **A literal** (a number, text, or `true`/`false`) where a concept value is
  expected, including a default like `size: Count = 20`: the type implements
  a conversion from that kind of literal. A literal the type refuses is a
  build error where it can be found at build time.
- **The current time:** with the time rule (actions read the current time
  themselves), compositions should rarely need `now`. If none uses it after
  the forum's time change, remove `now` from the language; otherwise a value
  type takes it through a conversion from the engine's time.
- **Aggregates** (`count`, `sum`, ...): say what they produce without a
  built-in type, for example a number that converts into the value type it is
  passed to or answered as, through the same literal conversion.

The checker can't see Rust impls, so a missing capability shows up when the
generated code is compiled; mark the traits with
`#[diagnostic::on_unimplemented]` so the message names the value type and what
the composition asked of it. Keep the existing rule that a value type is
known by name across the app.

## Everything else

- The forum's implementations define their own `Boolean`, `Count`, `Text`,
  and `Time` (with whatever Rust representation they choose) and implement the
  capabilities they use. No other code may special-case the four names.
- Update the composition-language note's examples only through the lead
  designer (don't edit `notes/`); report what the note should say.
- The stored schema may record value types by name; if their normalization or
  representation changes, follow `notes/engine/12-migrations.md`.

## Also: a timing-sensitive test

`transport-http`'s `lifecycle::shutdown_stops_accepting_and_drains_queued_requests_and_after_runs`
has timed out twice when the workspace tests run in parallel, and passes
alone. Make it independent of machine load (wait on the events it checks, not
on wall-clock margins) without weakening what it checks.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
dependencies. Don't commit, push, or edit `notes/`. No legacy code: nothing
left that treats the four names specially (check with a search). Workspace
tests, clippy with `-D warnings`, `fmt --check`, docs; the forum's regression
replay and persistence and crash tests five runs in a row. Report what you
built, net lines, the decisions you made, and the diagnostic a missing
capability produces.
