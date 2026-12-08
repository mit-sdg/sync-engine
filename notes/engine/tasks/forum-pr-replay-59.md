# Task: replay commons PR #59 on the new forum

Second pull request of the comparison (the first, #36, is in
`notes/engine/forum-comparison.md`, section 2: read it for the method and the
table's categories).

**PR #59, "Cheaper unread counts and concept indexes"** (`gh pr view 59 -R
mit-sdg/commons`, `gh pr diff 59 -R mit-sdg/commons`; read only). In commons
it changes how the forum counts unread notifications and adds MongoDB
indexes to several concepts (some of them course concepts the forum port
does not have: Assigning, Rostering, Tasking).

## What to do

1. **Understand the change:** what became cheaper, and why (which reads
   were slow before, what the indexes serve, what the composition change
   does).
2. **Measure first:** on the new forum, the cost of the same reads the PR
   made cheaper (the unread notification count, the unread items in a
   conversation, the other lookups its indexes serve), with enough data to
   show a difference (for example thousands of notifications for one user
   among many users). Say what the engine already does for these reads
   (identity fields are indexed automatically; `by_<field>` lookups).
3. **Make the change the new forum needs to match the PR's behavior and
   cost,** the way its language and engine express it; possibly nothing,
   possibly a query or a composition line. Measure again.
4. **Count both sides by category** as in the #36 table (design notes and
   specifications, concept code, compositions, computations; generated and
   tests apart), excluding commons' lines for the course concepts the forum
   does not have (list them).

## Rules

Run every build, test, and measurement restricted to cores 8–15
(`CARGO_BUILD_JOBS=8 taskset -c 8-15 …`): a benchmark is measuring on cores
0–7. Don't change the engine or codegen; if the forum cannot match the PR
without such a change, stop and report it. Don't commit or edit `notes/`.

## Report back

What the PR made cheaper and why, the measurements before and after on the
new forum, its diff (possibly empty), and the table.
