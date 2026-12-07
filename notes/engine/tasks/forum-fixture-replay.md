# Task: replay commons' forum fixtures against the new forum

Plan: `notes/engine/forum-port.md` ("How we know it behaves as commons
does"). The harness's rules: `notes/engine/06-running-compositions.md`, "The
fixture harness". Commons (read-only): `tests/wire/fixtures/*.json` and
`tests/support/wire.ts` (how commons runs them: step kinds, setup helpers,
placeholders).

## What to build

1. **The harness** (a test in `crates/forum`, with `serde_json` as a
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

## Done means

All eight fixtures pass (or each remaining difference is listed with its
reason), and the workspace's tests, clippy with `-D warnings`, `fmt
--check`, and docs pass.

## Report back

Per fixture: steps, passed, and every adaptation; every fix made and where;
anything that points to a bug in the language, codegen, or engine.
