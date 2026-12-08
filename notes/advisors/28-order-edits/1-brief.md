# Round 28: journaling changes to a seq's order

Answer only, a few short paragraphs: agree, or what you would do instead, and any hole. Repository:
/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon (branch rust-engine). Read
`notes/engine/08-persistence.md`, `crates/engine/src/sequence.rs`, and
`crates/engine/src/table/persisted.rs`.

## What we measured

On the forum benchmark, a reply's change set averages 67 KB, against under 300 bytes for a
reaction or bookmark: when a flow touches a `seq` set's order, the change set records the whole
order (`Change::Order { members }`), here all ~3,000 `Conversing.Nodes`, 76 KB of ids. So the log
fills a 64 MB segment every ~20 s under load, a checkpoint (a 14 MB snapshot, about a 1 s pause
for writes) follows each, every sync carries the big record, and the writer encodes 3,000 ids per
reply. With reads in parallel, the single writer is now the limit (four cores add 10%).

## Proposal

- A change set records a seq's order as the flow's positional edits, in order: `{id, from, to}`
  (`from` absent for an insert, `to` absent for a removal), the same edits the undo log already
  keeps. Replay applies them in order. Snapshots still hold whole orders.
- Replay checks each edit applies exactly (the id is at `from`; `to` is within the order) and,
  after the change set, that every inserted id is a row of the block, every removed id is not, and
  the order's length equals the row count. (Today it checks the whole order against the rows.)
- A new journal format version (v5); v4 stores refused with the recreate message, as for v3. No
  production stores exist.

Questions: is the per-change-set check enough to keep "every acknowledged change set reloads
exactly" (or what else, without O(n) work per change set)? Should edits be coalesced within a flow
(an insert then a removal of the same id) or recorded as they happened? Anything else in the change
sets likely to grow with the data the same way?
