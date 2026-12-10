# Task: a seq answers in its own order

Decided by the lead designer on 2026-12-10.

## The problem

A top-level `seq`'s order lives in an `Order` slot (`crates/engine/src/sequence.rs`):
a `VecDeque<Ref>`, where finding a member's position is a linear scan, and every
edit is logged as positions (`OrderEdit { id, from, to }`).

Lookups on a seq table don't follow that order. An index lookup by a field
(`TableRead::by_field`, behind generated `by_<field>` methods) comes back in
identity order, from the relation index's `BTreeMap`, and is exempt from the debug
shuffle because the table is a seq. Identity order matches the seq's order only
until a member moves. Stage members of a seq (`flags.open()` when Open is a stage
of the Flags seq) are shuffled like a set's. So a query like "the target's flags
in the order they were made" either scans the whole seq or depends on identity
order, which SSF says carries none.

The design notes already say what order should be: spaced tags, so moving a
member writes only that member (`notes/engine/05-store.md`,
`notes/ssf/introduction.md` section 10). The positional form was a stopgap from
before persistence.

## What to build

1. **Spaced tags in memory.** Each `Order` keeps, for its members, a `u64` tag
   with order = tag order (for example a `BTreeMap<u64, Ref>` plus a
   `HashMap<Ref, u64>`). An append takes the last tag plus a wide gap; a move takes
   a tag between its new neighbours; when there's no room, retag the whole order
   evenly (rare; no log writes). Remove, move, append, and "which comes first" are
   then O(log n), with no linear scans.
2. **Edits by identity, not position.** An order edit says which member and
   where it goes relative to another member: appended, moved before a member (or to
   the end), removed. Savepoint rollback, the journal, snapshots (the ordered list
   of members), recovery, and migrations all use this form; recovery assigns fresh
   tags. Tags never reach disk. Bump the persistence format version; no reading of
   the old format (no legacy code). The forum's stores under
   `example-apps/forum/tests/fixtures/` stand for old schemas, not old formats:
   convert each to the new format once, keeping its schema version and contents,
   and don't keep the conversion code.
3. **Lookups on a seq answer in the seq's order.** On a seq table, an index
   lookup by a field and the members of a stage come back in the seq's order
   (collect the k matches and sort by tag: O(k log k)). A plain subset declared
   `a set of` stays a set (shuffled in debug builds); a subset declared as a seq
   keeps its own order, as now. Release and debug builds then agree for every
   seq lookup.
4. **The forum's Flagging** goes back to its lookups: `get_open_targets` iterates
   the Open stage, and `get_flags` uses `by_target`, both now in the seq's order.
   Keep the regression test that reorders the Flags seq.

## Tests

Through the generated API where possible: a move then an index lookup and a stage
iteration (both in the new order); a move into a full gap (forces a retag);
rollback of a failed flow that moved, appended, and removed; recovery from the
log and from a snapshot after moves and retags, with the same order and the same
lookup results; a migration that keeps a seq's order; the existing persistence
order tests in the new form. The forum's replay, persistence, and crash tests.

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new dependencies.
Don't commit, push, or edit `notes/`. Field seqs (`Sequence<T>`, inside a row)
are unchanged. Workspace tests three runs in a row, clippy with `-D warnings`,
`fmt --check`, docs; no benchmarks. Report what you built, net lines, the
format change, and any lookup on a seq that still doesn't follow its order.
