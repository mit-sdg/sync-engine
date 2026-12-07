# Task: a smaller generated app (review round 3)

Follows `codegen-app-fixes-2.md` (merged as 624368f). Two fresh reviewers
(Astra, Sol) measured the forum's build and agree on a plan; their answers
are in `/mnt/dev-temporary/sync-engine/scratch/review-codegen-app-3/answers/`.

Measured at bcf0ff8: the forum's `app.rs` is 21,509 lines (plus 9,547 in the
generated concept modules); the forum library compiles in about 19 s from
scratch (LLVM IR generation the largest phase) and about 7.6 s after editing
one request; the build script takes about 2 s. Stubbing the application
`Wire` bodies saved the most compile time (19.4 s to 16.3 s), then views.

## 1. Bugs (each with a regression test)

1. **The generator edits finished Rust by search and replace** (removing
   `, after: &self.after` when the app has no `after` reactions), which
   rewrites a user's string literal (`"before, after: &self.after"` becomes
   `"before"`). Emit from the checked model only: decide once whether the
   app has an `after` queue and emit the matching fields; no helper
   selection by scanning `// used:` comments; no rewriting of rendered text.
2. **`request end()` fails to build** (`request_end` collides with a runtime
   helper). Runtime helpers live behind a module path; generated names are
   allocated in the namespace they live in.
3. **An action input named `tx` fails to build** (the wrapper's transaction
   shadows it). Wrapper parameters and generated locals come from one
   `Names` scope; unused bindings are known from the checked model
   (`BindingId`), not found by scanning identifiers.

## 2. Wire shapes declared once

Shared codec operations in `engine::wire` (object building, field lookup,
and small typed helpers for required, optional, defaulted, and set fields)
and one narrow `macro_rules!` that declares a row's or an input's fields
next to its struct, for example
`engine::wire_fields!(CreateThreadInput { title: required("title") });`.
One field-policy representation (a named struct, not a tuple) feeds both
the declaration and the codec. Keep field order, absent versus `null`,
defaults, duplicate set elements, identity-kind checks, named one-column
rows, and the `after` payload envelope. No proc-macro crate (decided: the
generator already knows every field; a derive adds a dependency for no
gain).

## 3. Shared flow logic in the engine

Plain engine functions for what every wrapper repeats: finishing an action
call (fault check, refusal, `undo_to`), unhandled actions in requests and in
reactions (keeping the action and path in the trace), one read handle for
all of an action's input member checks, and the `after` queue drain. Calls
with `on Code` keep their explicit match at the call site. Keep the
selection/execution split, fault precedence, and sibling order visible.

## 4. A compact request façade

One declaration per request yields the typed method and the registry entry
(`Request::new(…)`), reusing the generic `run_request`/`dispatch_request`.
The typed API stays (`app.login(now, seed, LoginInput { … })`); each
request's checked body stays ordinary Rust.

## 5. The generator

Read and render each concept once per app build and reuse its interface
for `as` instances (the build script renders them twice today). Give each
emitted shape one owner (refusal conversions once per action shape; view
bounds and order keys gathered once per case).

## Not in this task

A wire-only API without typed request methods, pruning direct calls, and
compiling the concepts as a separate crate for build speed (Astra measured
8–10 s saved on a full composition-only rebuild): each is a separate
decision, after this lands and is measured.

## Rules and done means

As before (`AGENTS.md`, no new dependencies, don't commit or edit
`notes/`). Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
the forum's replay still 410/411; snapshots regenerated and reviewed.

## Report back

For each section: what changed, its tests; line counts of the generator,
the Blog snapshot, and the forum's `app.rs`; the forum library's compile
time from scratch and after a one-request edit, before and after, measured
the same way.
