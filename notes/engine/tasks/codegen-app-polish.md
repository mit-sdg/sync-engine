# Task: the generated app, verification fixes and polish

Follows `codegen-app-size.md` (merged as 20a9ac1). Two fresh reviewers (Astra,
Sol) verified the refactor; answers in
`/mnt/dev-temporary/sync-engine/scratch/review-codegen-app-4/answers/`. Each
fix gets a regression test.

## Correctness

1. **A concept parameter named `From` fails to build:** `wire_identity!`
   writes `impl From<…>` unqualified. Qualify every standard name the engine
   macros use (`::core::convert::From`, …).
2. **Sets.** Set decoding stays strict everywhere, rows and `after` payloads
   included: a set has no duplicates (decided; nothing is saved yet, so no
   old payloads need to decode). The typed boundaries normalize set inputs
   as typed requests already do, so a view called through its typed method
   (`app.wrapped_choices(0, vec![1, 1])`) sees `[1]` and its row round-trips.
3. **`build_app` names its output from the input's extension:** an app file
   not named `*.app` writes `blog.rs`, not `app.rs`. The writer is told which
   output is the app.
4. **A view's row alias can collide with a structural row**
   (`view authorBody(n: Count) : (size)` against the existing
   `AuthorBodyRow`): reserve public view-row names before structural rows,
   from one allocator.
5. **The `after` envelope's diagnostics:** a non-string `reaction` reports
   `Expected("string")` again.

## Plainer generated code

- View bodies without intermediate collections or clones (Blog's
  `view_recent_posts`: an iterator collected only to loop over it, `details`
  cloned to take `body`, rows taken apart and rebuilt).
- Sibling execution through one engine helper that does the debug
  bookkeeping (savepoint, `check_siblings`), with both passes and each named
  reaction still visible in the generated action function.
- The `after` envelope (`reaction`, `version`, `payload`) in one helper;
  object construction without an intermediate vector.
- A view's signature uses its own row name (`TopicPageRow`), not the name
  of an unrelated row with the same shape.
- Macro bodies and request declarations emitted indented and readable, the
  request declaration with named properties.
- Unused `cx` / `flow` parameters named `_cx` / `_flow` from the checked
  model, not `#[allow(unused_variables)]` on each; no block around a single
  call; no clone where a value is used for the last time.

## Rules and done means

As before. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
the forum replay still 410/411; snapshots regenerated and reviewed.

## Report back

Each item: the change and its test; line counts of the Blog snapshot and
the forum's `app.rs`.
