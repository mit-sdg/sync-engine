# Task: queries receive the rows of the members they're given

From advisor round 36 (`notes/advisors/36-one-row-queries/`), where both
advisors chose this. Today, generated code checks that a member input is one
of the concept's members before calling a query, and the implementation then
looks the row up again with `tx.tasks().get(task)`. For a query that answers
exactly one row (`getTask(Task) : (Title, ...)`), the impossible `None` can't
be handled without `expect`, and the code guidelines forbid that.

## What to build

- **The check is the lookup.** For each input of a query that names a member
  of the concept's own set or seq, the generated caller looks the row up once,
  on the read transaction it passes, and hands the query a view:
  `fn get_task(&self, tx: &ReadTx<'_>, task: TaskView<'_>) -> GetTaskRow`. The
  view exposes `id()` beside the row's fields.
  - **A non-member** behaves as now: `<Part>NotFound` for an exactly-one
    query, an empty answer for `optional` and `many` queries.
  - **Several member inputs:** one view each, checked in parameter order.
- **An optional member input** arrives as `Option<TaskView<'_>>`: absent is
  `None`, and a present id that isn't a member behaves as above.
- **Stays an identity:**
  - a parameter's identity (another concept's member);
  - an action's member inputs, because actions hold `&mut Tx` and can remove
    the member;
  - a collection of members in a query input (`set of Task`). Report whether
    any exists; leave it as ids if so.
- **Implementations:** update every query in the forum and in
  `crates/codegen-tests` to read the view instead of looking the row up again,
  and remove the code that handled the impossible `None`.
- Regenerate the codegen snapshots (`UPDATE_EXPECTED=1`) and review the
  diff, along with `Forum.flow` and `client.ts` if they change. The HTTP API
  stays the same.

## Tests

- An exactly-one query reading only its view, with no `Option` anywhere in
  the implementation.
- A non-member answers `<Part>NotFound` without calling the query.
- An optional member input, both absent and stale.
- Two member inputs where the second is stale.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new dependencies.
Don't commit, push, or edit `notes/`. Workspace tests three runs in a row,
clippy with `-D warnings`, `fmt --check`, docs; no benchmarks. Report the
queries changed, net lines, and how the generated caller looks for one query.
