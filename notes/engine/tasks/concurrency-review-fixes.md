# Task: fixes from the concurrency review

Two reviewers (GPT-6.2 Astra, Opus 5.5) read group commit (9e0c03b4) and
parallel reads (02396fb8). Their reports and the tests they wrote are in
`/mnt/dev-temporary/sync-engine/scratch/review-concurrency/`: `astra/`
(`tests.rs.diff`, `group_tests.rs.diff`, `undrained.diff`) and `opus/`
(`time-order.patch`). Bring their tests in, adapted to the code's style.

## Fix

1. **Time order.** The writer takes `now` before the write lock, so a
   reader can answer at a later time without a write that then commits
   with an earlier one. Take `now` and the seed after taking the write
   lock, in the HTTP write path and in `Work::Local`; add Opus's
   time-order stress test.
2. **Release after an in-process sync.** A `WriterHandle::run` callback
   that syncs leaves `committed == durable`, so the writer skips
   `Release::advance` and durable answers stay pending. The writer always
   brings `Release` up to the app's durable sequence.
3. **Shutdown with `after` work that cannot progress.** If a run can
   neither finish nor record its failure, the writer stops with an error
   and `serve` returns one; never `Ok` with runs still pending.
4. **Readers take only the clock.** A read flow cannot use a seed: no
   entropy per read, and no seed failure on the read path. Say what a
   read's fault trace records instead.
5. **The kill test checks the read rule.** Several readers, no sleeps; it
   must fail when readers release at once (show it), and it asserts that
   the case happened: some released read showed a write whose answer had
   not yet been released when the read was sent.
6. **The turnstile stays** (the standard `RwLock`'s policy depends on the
   platform): one short comment saying so, and a test that a writer gets
   in within a bound under overlapping readers.
7. **No app thread waits on the writer:** one thread-local marker on the
   writer and reader threads; `run` and `run_shared` from either return
   `Reentrant` (replacing the thread-id check).
8. **A reader that fails or panics** fails the release and stops the
   server: a test.
9. **Cuts:** a read's `now` clamped in one place; `Request::writes()`
   derived from the `Invoke` variant (no separate field); `drain` syncs
   once after its runs, not after each.

## Decided after the review (see 09, "After the review")

10. **A torn batch** (Astra's first finding): instructions follow in a
    message; don't start it before.
11. **A read right after a reply sees that request's `after` runs**
    (Astra's third finding): instructions follow in a message.

## Rules and done means

Follow `AGENTS.md`. No new dependencies. Don't commit, push, or edit
`notes/`. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
the concurrency, paused-sync, and kill tests five runs in a row; for 1, 5,
and each later fix, show that its test fails without the fix. No
benchmark; it runs after this on a quiet machine.
