# Task: win back the seq-order slowdown

Since `b2821959` (seq order as tags, journal v6) and `707a908c` (seven forum
sets became seqs), the forum benchmark is slower on one core than `9129200a`:

- 6.9% fewer requests/s at 1 client and 8.3% fewer at 100;
- read and write p99 up 22% and 25% at 100 clients;
- server CPU per request up from 1.97 to 2.23 ms;
- journal growth unchanged
  (`example-apps/forum/bench/results.md`, "Seq order and the forum").

So the cost is CPU in the server. The latest feed accounts for about half of
the extra time at 1 client; at 100 clients the inbox and profile reads, and
the reply, reaction, and bookmark writes, grew most.

## What to do

1. **Profile before changing anything.** Compare the two builds on the
   latest feed, the inbox, and a reply, at 1 and 100 clients. Report where
   the extra time goes.
2. **Fix it in the engine, not with forum-specific workarounds.** Likely
   suspects, to confirm or rule out:
   - `Order::sorted` looks up every match's tag in a SipHash `HashMap`. A
     member's tag could live where finding it is an array access (the paged
     table already indexes rows by identity number).
   - Every lookup on a seq collects and sorts, even when its matches are
     already in order. Appends follow identity order, so an O(k) check that
     the matches are already sorted would usually skip the sort.
   - Appends now update a `BTreeMap` and a `HashMap`.
   - Order edits are checked at every commit.
3. **Keep the meaning:** lookups still answer in the collection's order, the
   journal format stays v6, and nothing about SSF changes.

## Measure

- **Machine:** the same quiet machine, in the same session.
- **Before:** the release build of `9129200a` is already built in the
  detached worktree `/mnt/dev-temporary/sync-engine/worktrees/bench-before`,
  with target `/mnt/dev-temporary/sync-engine/targets/bench-before`. Reuse it
  as-is and don't rebuild it with another checkout's target.
- **After:** your build.
- **Runs:** one core, 1, 10, 50 and 100 clients, median of three runs.
- **Target:** within 2% of `9129200a`'s requests/s at every level, with
  p99s at most 5% higher. If that's out of reach, report what remains and
  why.
- **Quiet runs:** check `pgrep -af "cargo|bench"` before each run.

## Rules and done means

- **Process:** follow `AGENTS.md` and `notes/engine/code-guidelines.md`.
  Don't commit, push, or edit `notes/`. No new dependencies.
- **Checks:** workspace tests three runs in a row, clippy with
  `-D warnings`, `fmt --check`, and docs.
- **Results:** add a dated section to `example-apps/forum/bench/results.md`
  in its style, with the `.json.gz` summaries next to it, as earlier sections
  do.
- **Report:** the profile, the fixes, the before/after table, and net lines.
