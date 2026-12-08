# Round 28 · Opus 5.5

**Agree, with two holes in the proposed check; the fix stays O(k).** Recording the flow's
positional edits is right: they are the undo log's edits, and whole orders stay in snapshots.
Checking "the id is at `from`" proves every removal and move touched a real member.

- **Hole 1, a duplicate insert:** order `[a, b]`, rows `{a, b}`; a change set creates row `c` but
  inserts `a` again. Length 3 equals the row count, and `a` is a row: every proposed check passes.
- **Hole 2, a create and a delete cancel out:** order `[a, d]`, rows `{a, d}`; the change set
  deletes `d` and creates `c` with no order edits. Lengths match and nothing was inserted or
  removed.

**The check that closes both:** while applying row changes, note created rows (absent before,
present after) and deleted rows; reduce the edits to a net count per id (+1 insert, −1 removal);
require the +1 ids to be exactly the created rows, the −1 ids exactly the deleted rows, every other
id net 0. By induction the order is a permutation of the rows after every change set. Keep one full
permutation check at the end of loading (O(n) once), and run the same O(k) check at commit before
acknowledging ("what is acknowledged is what reloads"), so an engine bug faults its flow instead of
writing a record that refuses to load.

**Record edits as they happened; don't coalesce** (each edit shifts the others' positions; the
undo log is already the correct sequence). Spell out the replay semantics: remove at `from`, then
insert at `to` as an index after that removal, as `put` does. Test savepoints: a rolled-back nested
edit must not appear. Optionally keep `Order { members }` as a fallback for a flow whose edits would
encode larger than the whole order (matters only once bulk reorders exist).

**Other growth of the same kind:** rows whose fields are collections (`encode_stored(row)` writes
the whole row, so a `Sequence<T>` or set field is rewritten on every touch; audit the forum); one
global order across all `Conversing.Nodes` (each live edit pays an O(n) `position()` scan and
VecDeque shift: microseconds at 3,000, worth an id→position index or per-parent order at 100k);
history never pruned (failed `after` runs, expired sessions) grows every snapshot and load, so give
it a retention policy.
