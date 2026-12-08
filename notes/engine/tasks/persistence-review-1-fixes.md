# Task: persistence, first review's fixes

Two fresh reviewers (Astra, Sol) read steps 1 and 2 at 445872e4; their
answers, with reproductions (Astra's as a patch), are in
`/mnt/dev-temporary/sync-engine/scratch/review-persistence/answers/` and the
reviewers' scratch directories. Plan: `notes/engine/08-persistence.md`.
Every fix gets the reviewers' reproduction as a regression test. The bar:
no acknowledged write is ever lost, changed, or half applied; a crash at any
moment leaves data that loads; the only automatic repair is one torn final
record.

## Release blockers

1. **The tail rule.** Walk frames by their lengths, never by guessing at
   payload text. The first bad frame is a torn tail only if its declared
   extent reaches the end of the last segment (nothing after it); then it,
   and only it, is truncated. Any bad frame with bytes after it, two bad
   frames, or a length that cannot be trusted with data after it: refuse,
   naming the file, offset, and sequence. Recovery reads no further than it
   must. (Both reviewers: two damaged frames were truncated as one tail.)
2. **Every acknowledged change set reloads.** A committed write to an owned
   table under an identity beyond the durable counter (an identity
   allocated in a refused flow and used later, or a future identity decoded
   from the wire) either carries the counter it needs in the same change set
   (a legitimately allocated identity) or faults before acknowledgement (an
   identity never allocated). After every commit, the durable counter covers
   every stored row. (Astra: a store that refused to reopen.)
3. **Every stored value round-trips exactly.** An optional field whose
   inner type encodes as `null` (`Option<()>`) keeps "present" apart from
   "absent"; a raw `Value` field keeps a decimal apart from a string. Use
   the smallest exact encoding, or refuse such a field at build time with a
   message; add a test that round-trips every row type of the forum and the
   Blog app through the codec. (Sol.)

## Must fix

4. **Normalization versions are scoped:** two value types with one name in
   different concepts no longer overwrite each other's version; the
   description records the version per concept (or requires every
   implementation of a shared name to agree), and a bump is always caught.
5. **The compatibility check is exactly the additive rule:** refuse a
   removed unique key, a changed or removed parameter binding, a different
   concept under the same instance name, and a change to containment rules
   (add containment to the description).
6. **Failed `after` runs are history:** an archived failure carries a
   self-contained summary (reaction name, payload as stored JSON, the error,
   `now`, `seed`) instead of a process-local trace id, and does not have to
   decode against the current reactions (a retired reaction no longer
   blocks a start); pending runs still must decode.
7. **The lock is released explicitly** when the journal is dropped (a child
   forked before `exec` no longer holds it); regression with a forked child.

## Command and format

8. `verify --expect <seq>` checks that a backup reaches an independently
   recorded sequence; `verify` also checks the structural invariants it can
   see from the stored schema (every row within its origin's counter).
9. `dump` keeps singleton presence (absent, present with no fields, present
   with fields); `dump --until <seq>` reads no further than that sequence.
10. `FORMAT.md` complete enough for an independent reader: the schema
    grammar, block and atom tags, pair, stage, and singleton-subset layouts,
    the checkpoint's shape, the JSON restrictions; a byte fixture with a
    header, a snapshot, a schema transition, and a fieldless singleton, with
    the expected decoded output; a test that a small reader written only
    from `FORMAT.md` (a short script, run with Bun) decodes it.

## Smaller

- One fold of counters, rows, singletons, and orders shared by engine
  replay and `dump` (one definition of singleton presence).
- The shared JSON writer enforces nesting and duplicate keys as it writes
  (no re-parse of every payload); recovery does not keep decoded commits a
  selected snapshot already covers.
- A schema transition's checkpoint counts as a retained checkpoint (no
  writing the same state twice), if selection and pruning can share one
  representation simply.

## Tests to add

Two generated builds across each supported schema transition (old build
writes, new build opens); a backup copied while segments rotate and old
files are pruned; a second crash during recovery (after truncation, before
its sync).

## Rules and done means

Follow `AGENTS.md`. No new dependencies. Don't commit, push, or edit
`notes/`. Workspace tests, clippy with `-D warnings`, `fmt --check`, docs;
persistence tests five runs in a row; the forum replay 410/411.
Another worker is adding the forum's data directory (`serve.rs`, the forum
README, kill tests) in parallel; stay in `engine`, `codegen`, `persistence`,
and their tests.
