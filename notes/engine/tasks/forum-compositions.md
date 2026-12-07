# Task: the forum's app file and compositions

Plan: `notes/engine/forum-port.md`. The language:
`notes/compositions/02-language.md`. The forum's concepts are in
`crates/forum/app/concepts/` (23 concepts, implemented and tested). Guides:
`notes/compositions/drafts/language-v12-examples.md` (32 commons compositions
already written in the language, several from the forum) and
`notes/compositions/drafts/sweep-forum.md` (every forum composition's
verdict and the hard cases), and
`notes/compositions/drafts/concept-changes-before-after.md` (decided
concept changes). Commons (read-only): `src/compositions/forum/`, the access
pieces named in the plan, and `design/compositions/`.

## What to write

- `crates/forum/app/Forum.app`: the forum's concepts and their bindings
  (`Roling [Context = Hosting.Forum or Conversing.Conversation]` and so on).
- `crates/forum/app/compositions/*.composition`: every composition in
  commons' `src/compositions/forum/` and the access pieces in scope, one file
  per commons module, with the same requests (names and addresses), reactions,
  and views, behaving as commons does.
- A test that reads and checks them all with no diagnostics
  (`concept::read`, `app::read`, `composition::read` and `check`), and the
  forum's flow tree as a tracked snapshot.

Where the language or a concept cannot express something commons does,
stop and list it (with commons' file and lines) rather than working around
it; small concept adjustments are fine if you list them.

Rules: `AGENTS.md`; no Rust code generation yet (the generator is being
written in parallel); do not commit, push, or edit `notes/`. Report back
with the files, counts of requests, reactions, and views, every adaptation,
and anything not expressible.
