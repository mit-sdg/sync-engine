# Task: the forum's feeds and inbox page

Paging is done in the forum, with no engine or language change, the way the
drivers already page (`Timing.dueBy(limit, after)`, `Mailing.getPending(limit,
after)`). Today `/threads/latest`, `/threads/activity`, and
`/notifications/inbox` build the whole list on every request, computing every
thread's tags, lock, resolution, post summary, reply count, and participants.
A view's `limit` would cut the answer but not that work, so the page has to
be chosen in the concept query, before the view computes anything per row.

## What to build

- **Concept queries take an optional page.**
  - `Conversing.getConversations` and `Notifying.getInbox` gain
    `limit: optional Count` and `after: optional <member>`, both newest first:
    - with `after`, the answer starts past that member;
    - a cursor that names a missing member answers no rows, as in the drivers;
    - with no `limit`, the whole list comes back, exactly as now.
  - `getConversationsByLastActivity` gains only `limit` (the N most recently
    active): its order changes as threads get replies, so a member cursor
    would skip or repeat threads.
- **Requests pass the page through.** `/threads/latest` and
  `/notifications/inbox` take optional `limit` and `after`, and
  `/threads/activity` takes an optional `limit`. The views compute per-row
  data only for the page.
  - Answers keep their shape: a page shorter than `limit` is the last one.
  - Without `limit`, every endpoint answers exactly as now, so the demo
    (commons' own frontend), the commons fixture replay, and the comparison
    are unchanged.
- **Implementation:** conversations and notifications are seqs appended in
  creation order. Newest first is reverse seq order (ties already follow the
  seq), so a page needs no sort; walking to the cursor is fine at forum sizes.
  Don't add engine API for it.
- Regenerate `Forum.flow` and `client.ts`.

## Tests and measurement

- **Tests:** a first page, a middle page by cursor, the last short page, a
  missing cursor, `limit` 0, and paging while new threads arrive (no thread
  repeated or skipped in creation order). The fixture replay and HTTP tests
  stay unchanged.
- **Measurement:** extend the benchmark so it can request the feed and inbox
  in pages of 20, as a Rust-only measurement beside the unchanged commons
  comparison. On one core at 1 and 100 clients, compare the paged and unpaged
  feed and inbox, with three runs each, on a quiet machine. Add a dated
  section to `example-apps/forum/bench/results.md` with its `.json.gz`
  summaries.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new dependencies.
Don't commit, push, or edit `notes/`. Workspace tests twice, clippy with
`-D warnings`, `fmt --check`, docs, and benchmarks only once the code checks
pass and nothing else runs. Report the API added, net lines, and the numbers.
