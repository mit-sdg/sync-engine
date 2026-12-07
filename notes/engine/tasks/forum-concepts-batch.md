# Task: more forum concepts (one batch)

Same as `notes/engine/tasks/forum-concepts-1.md` (read it: the decided
concept changes, what to read, the rules, done means), for a batch of
concepts, in the pattern the first task set: `crates/forum` and
`apps/forum/concepts/` already hold Hosting, Authenticating, Sessioning,
Profiling, and Roling; follow how they are written, tested, and documented.

Each concept: a `.concept` file translated from commons'
`design/concepts/<Name>.md` (decided changes applied), a Rust implementation
ported from commons' `src/concepts/<name>/`, and commons'
`tests/concepts/<name>.test.ts` ported to Rust tests. Where a field holds
another concept's identity, it is a parameter (`[Item]`); where it holds one
of the concept's own members, use the generated identity lookups
(`by_<field>`) instead of scanning. Add each module to the crate with a
one-line change, so parallel batches merge cleanly.

The batches (each worker does one, in its own worktree):

- **b2, content:** Posting, Conversing, Trashing, Revising, Formatting,
  Linking.
- **b3, engagement:** Notifying, Mailing (the queue only; delivery is the
  outside-world piece), Subscribing, Tracking, Reacting, Bookmarking.
- **b4, moderation and organization:** Flagging, Locking, Pinning, Tagging,
  Categorizing, Resolving.

Do not commit, push, or edit `notes/`.

## Report back

Each concept's actions and queries (signatures only), every adaptation from
commons, line counts, and judgment calls.
