# Task: forum queries answer exactly one row when the member is all they need

Queries now receive the rows of the members they're given, and a missing
member never reaches them (`notes/spec/02-actions-and-queries.md`, "Queries").
Several forum queries are declared `optional` only because the member might
be missing, and their implementations now always answer `Some`. Declaring
them exactly-one makes the specs say what they mean: exactly one row is
right when every output follows from the inputs' rows and required state.

## What to change

- **Candidates:** `Authenticating.getUsername`, `Posting.getPost`,
  `Categorizing.getCategoryDetail`, `Roling.getRoleDetail`,
  `Conversing.getConversation`, `Conversing.getItem`, `Conversing.getRoot`,
  and `Mailing.getStatus` (which becomes `(sentAt: optional Time)`). Find any
  others of the same kind.
- **Change a query only if** its implementation answers `Some` for every
  member it receives, and its callers, compositions and drivers, don't
  depend on the empty answer to produce an error code or a branch. Where a
  composition used the empty answer to produce its own error (for example a
  `check exists`), keep the query `optional` unless the generated
  `<Part>NotFound` gives the same HTTP status and code; say which.
- **Following a reference** (`getRoot` reads the root node) is guaranteed
  only at commit. Keep such a query `optional` if a flow can call it after
  removing the referenced member.
- **Hard constraint:** the forum's wire replay against commons' fixtures
  stays exactly as it is (410 of 411 steps match), as do the HTTP tests. If a
  change would alter any fixture step, don't make it.
- Update the implementations (no `Option` left where the answer is exactly
  one), regenerate `Forum.flow` and `client.ts`, and record each change to the
  HTTP API in the report.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new dependencies.
Don't commit, push, or edit `notes/`. Workspace tests twice, clippy with
`-D warnings`, `fmt --check`, docs; no benchmarks. Report each query changed or
kept, and why.
