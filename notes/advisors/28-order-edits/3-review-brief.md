# Review: journal order edits (format v5)

A correctness and reliability review of our own open-source storage code, tested only on local
temporary directories.

Repository (read-only for you): /home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon, branch
rust-engine, commit 11c36eda "Journal order edits, not whole orders". The decision it implements:
`notes/engine/08-persistence.md`, section "Order edits", with the advisor answers in
`notes/advisors/28-order-edits/`. Format: `crates/persistence/FORMAT.md`. Rules: `AGENTS.md`,
`notes/engine/code-guidelines.md`.

The guarantees: every acknowledged change set reloads to exactly the state that was acknowledged; an
inconsistent change set faults its flow before anything is appended; replay refuses (naming file,
offset, sequence) anything that does not apply exactly; a rolled-back nested step leaves no edit in
the change set; a `seq`'s order is a permutation of its rows after every change set and after loading.

Please answer:
1. **Break a guarantee:** a test or a crafted log for each problem, and its consequence (interleaved
   inserts, moves, removals; savepoint rollbacks; a row deleted and recreated in one flow; edits on
   several `seq` blocks; the edit and row checks at commit and at replay; snapshots plus later edits;
   torn tails from group commit).
2. **The check:** does it close both holes from round 28 (a duplicate insert; a created and a deleted
   row cancelling out) and any other you find, in O(k)?
3. **Minimality and tests:** concrete cuts; gaps; anything nondeterministic (hash-map order in output).
4. **Verdict:** HAPPY, or the changes you need first.

Rules: read only; do not edit the repository. Scratch under
/mnt/dev-temporary/sync-engine/scratch/review-order-edits/<your name>/ (copy with `git archive`),
CARGO_TARGET_DIR there too. Cargo is ~/.cargo/bin/cargo. Delete build directories when done.
Answer in your final message.
