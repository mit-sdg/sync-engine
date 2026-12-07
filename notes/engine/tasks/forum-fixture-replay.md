# Task: replay commons' forum fixtures against the new forum

Plan: `notes/engine/forum-port.md` ("How we know it behaves as commons
does"). The harness's rules: `notes/engine/06-running-compositions.md`, "The
fixture harness". Commons (read-only): `tests/wire/fixtures/*.json` and
`tests/support/wire.ts` (how commons runs them: step kinds, setup helpers,
placeholders).

## What to build

1. **The harness** (a test in `example-apps/forum`, with `serde_json` as a
   dev-dependency): builds the forum `App` with a fixed clock, seed, and
   entropy; runs each fixture's steps through the request registry by
   address; maps setup steps (`register-user` and the others the fixtures
   use) to helpers that call the concepts' actions directly; compares every
   answer field by field: identities through placeholders by order of first
   appearance (`uuid#1`, …), times against the fixtures' `<date>`
   placeholders, lists whose order the forum does not promise as multisets,
   and classification values with the spelling commons used (a mapping at
   the edge; see the open question on wire casing).
2. **Run the eight forum fixtures:** `threads`, `moderation`,
   `notifications-mentions`, `profiles-userpages`, `reactions-bookmarks`,
   `revisions-posts`, `feed-satellites`, `forum-links-pins-unread-account`.
3. **Fix every mismatch** in the forum's compositions or concepts (or, if
   the cause is in the language, codegen, or engine, stop and report it with
   the failing step). A step that depends on something out of scope is
   listed and explained, not silently skipped.

## What exists to build on

- `codegen::build_app(concepts, app file, compositions dir, out, …)`
  generates `app.rs`; `crates/examples/build.rs` shows the call, and
  `crates/examples/src/blog/` shows the app module, the `Concepts`, and the
  computations (`crate::Computing`). The forum's `build.rs` today generates
  only the concepts: switch it to `build_app` over `app/`.
- The forum declares computations (`formattingSource`, `mentionHandle`,
  `mentionedUsername`, `mailRecipient`, `notificationMailText`,
  `notificationMailHtml`, `setupSecretMatches`): implement them in the forum
  crate, ported from what commons does at those points.
- The generated registry is `REQUESTS` (name, address, a dispatch function
  from a wire `Value` to `Reply<Value, Code>`). `crates/examples/src/blog/tests.rs`
  (`replays_commons_account_resolution_through_the_registry`) is a small
  replay of one commons fixture through it: start the harness from that
  pattern, as its own module in the forum's tests.

## What the fixtures hold (counted 2026-12-07)

- **411 steps:** 370 `send` (to request addresses), 23 `setup`
  (`register-user`), and 18 `concept` steps that call a concept action or
  query directly (`Tracking._getUnread`, `Trashing.trash`, `Locking.lock`,
  `Reacting._countByKind`, …): map these to the app's per-instance action
  and query functions, with commons' leading `_` dropped.
- **Error codes** are spelled `ITEM_ALREADY_PINNED`; the port's are
  `ItemAlreadyPinned`. Map them at the edge (a transport's job), and
  `BadInput` to `INVALID_INPUT` (21 steps). `VALIDATION_FAILED` and
  `PASSWORD_INVALID_LENGTH` come from commons' concepts; match them in the
  port or list them.
- **Wire aliases** that commons accepts: the forum context sent as the text
  `"forum"` (roles, pins), and a role by name (`"role": "administrator"` in
  `/roles/revoke`). Prefer a mapping at the edge that turns `"forum"` into
  the forum's identity; a role by name is a request-level difference: port
  it as a request input if commons' fixture needs it, or list it.
- Fixture identities such as `00000000-0000-4000-8000-00000000dead` are
  ghosts: the edge decodes them as an identity of the expected kind that is
  not a member, so the answer is the port's own `NotFound` path.

## Done means

All eight fixtures pass (or each remaining difference is listed with its
reason), and the workspace's tests, clippy with `-D warnings`, `fmt
--check`, and docs pass.

## Report back

Per fixture: steps, passed, and every adaptation; every fix made and where;
anything that points to a bug in the language, codegen, or engine.
