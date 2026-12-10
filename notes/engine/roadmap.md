# Engine roadmap

Status as of 2026-12-07: SSF, the `.concept` file, and the action and query
syntax are decided ([../ssf/](../ssf/), [../spec/](../spec/)). The `concept`,
`codegen`, and `engine` crates read a concept, generate its Rust, and run its
state in memory; three example concepts run their principles as tests.

## First milestone: the state engine

Build only on what is already decided: a concept's SSF state becomes typed
Rust and an in-memory store that enforces everything at commit.

- Parse a concept's state section.
- Generate typed Rust from it: row types, classification enums, singleton and
  subset accessors.
- Keep the state in memory, with transactions.
- Allocate identities with the agreed promises.
- Check the five promises at every commit.
- Run a minimal startup flow, so plain singletons get their first value.

Actions in this milestone implement generated traits and are called directly
by tests: no reactions, no HTTP, and no query language yet. Those depend on
compositions and the server.

When it is done, every example concept in
[../proposals/2026-12-ssf-email/ssf-example-concepts.txt](../proposals/2026-12-ssf-email/ssf-example-concepts.txt)
becomes a test: featuring a draft fails, a second open flag fails, archiving
drops `publishedAt`, and so on.

## Decisions

| # | Decision | Status |
| --- | --- | --- |
| 1 | First milestone scope: the state engine above | accepted 2026-12-06 |
| 2 | The concept file format | decided: [../spec/01-concept-file.md](../spec/01-concept-file.md) |
| 3 | How `.concept` files are parsed | decided: [01-parsing.md](01-parsing.md) |
| 4 | Code guidelines | decided: [code-guidelines.md](code-guidelines.md) |
| 5 | Workspace layout | decided: one `concept` crate to start, shared `concepts/` test files at the root ([01-parsing.md](01-parsing.md)) |
| 6 | How Rust code is generated from a specification (build script, procedural macro, or runtime schema) | decided 2026-12-06: a build script, a `codegen` crate, stage fields in enum variants, one module per concept ([04-codegen.md](04-codegen.md)) |
| 7 | Value types in Rust: required traits, and enforcing normalized decoding | open |
| 8 | Storage and transactions inside the engine: layout, indexes, savepoints, snapshots | first milestone decided 2026-12-06: one writer at a time, replayable interface for parallel flows later ([05-store.md](05-store.md)) |
| 9 | Whether the checked schema is saved to a file for code generation | decided 2026-12-06: no ([04-codegen.md](04-codegen.md)) |

## Progress

- **Done (2026-12-06):** the `concept` crate reads `.concept` files: the layout
  reader, the sections, the grammar for every SSF line form, and "what was
  written" with positions. 30 tests: every rule's form, the eleven example
  concepts, expected messages for bad files, and random input that must never
  panic.
- **Done (2026-12-06): checking** ([02-checking.md](02-checking.md)). The
  `concept` crate turns what was written into a checked schema: names and
  plurals, subsets and stages, fields and classifications, uniqueness,
  containment, and near-miss warnings. Implemented by GPT-6.2 Sol workers
  from the design (briefs in [tasks/](tasks/)), steps 4 and 5 in parallel.
  83 tests.
- **Done (2026-12-06): decisions 6, 8, and 9** ([04-codegen.md](04-codegen.md),
  [05-store.md](05-store.md)). The `codegen` crate generates each concept's
  types and a transaction handle from a build script; the `engine` crate
  keeps the state in memory with one writer and an undo log, and checks the
  five promises at commit. Two independent review rounds.
- **Done (2026-12-06): actions and queries**
  ([../spec/02-actions-and-queries.md](../spec/02-actions-and-queries.md)).
  `concept` reads and checks them; `codegen` generates the `Actions` and
  `Queries` traits, refusal enums, and a read-only `ReadTx`. Publishing,
  Flagging, and Sessioning implement them in `examples` (now `codegen-tests`).
- **Done (2026-12-07):** faults never reach concept code (advisor round 16),
  and the review fixes for actions and queries in `spec` (round 17).
- **Decided (2026-12-07):** compositions piece 1, the application file
  ([../compositions/01-application-file.md](../compositions/01-application-file.md)),
  and an SSF rule: a value type cannot take a name the concept already uses.
- **Next:** the second milestone below (the composition language, the
  engine, and commons' forum). Implementations for the other eight example
  concepts come along the way.

## Second milestone: the composition language, and commons' forum on it

Set by the lead designer on 2026-12-07. Correctness first: everything works
and has no known bugs before anything is optimized or extended.

1. **The readers:** `source` (shared), `concept`, `app`, `composition`
   (grammar, then names and types, then the semantic rules, then the flow
   analysis), as decided in [../compositions/](../compositions/).
2. **Code generation and the engine:** Rust for the app (requests,
   reactions, views, computations); the engine registers and runs
   compositions, with built-in Requesting, `after` runs, and startup; dense
   rows and identity-field lookups ([05-store.md](05-store.md)).
3. **A way to call requests in tests** (in process). HTTP comes later.
4. **Commons' forum, and only the forum** (no course features, no in-class
   activities): its concepts as `.concept` files with Rust implementations,
   its compositions as `.composition` files, and tests that show it behaves
   as commons does.
5. **A before/after comparison** of the forum's backend: commons' TypeScript
   against the new version.

**Progress (2026-12-07):**

- Done: the `source` crate; `concept` (renamed from `spec`); `app` (reading
  and checking `.app` files); `composition` (reading, checking, and flow
  analysis with the flow tree); the engine support for compositions
  (savepoints, `Call` and `Reply`, dispatch traces, entropy, the wire
  format); dense rows and identity lookups; all 23 forum concepts
  implemented, with 114 tests ported from commons; Formatting on
  `pulldown-cmark` and `ammonia`.
- Done: the fixtures move (`fixtures/`); the forum moved to
  `example-apps/forum/` (`crates/` holds only the engine's own crates); the
  forum's app file and compositions (97 requests, 27 reactions, 77 views; no
  diagnostics); generating the app (requests, reactions, views, `after`
  runs, the registry; the Blog acceptance slice, 15 tests); unchecked client
  identities as flow-tree entries.
- Decided on the way: true/false query results are `Boolean` and are
  conditions directly; value types are known by name across the app; a
  concept's own members answered by it count as members; `answer
  (account.username)` answers `username`.
- Done since: the identity analysis review fixes (two reviewers); the
  generated app's review fixes (returned members checked, name capture,
  set inputs, after-run archiving, fewer clones, views without a write
  flow); advisor round 23 (identity singletons set by startup, text into
  identities through computations, `app.without_reactions`); the forum
  builds its generated app (about 20,700 lines) with clippy clean.
- Done: the fixture replay: 410 of commons' 411 forum steps match; the one
  left is a bug in commons' own fixture (`user` sent where the query reads
  `reactor`). A view's declared rows keep their names on the wire (decided
  on the way).
- Done: the before/after comparison
  ([forum-before-after.md](forum-before-after.md)); two review rounds of the
  generated app, fixed.
- Measured: the forum's generated app is about 21,500 lines; rebuilding the
  forum crate takes about 32 s in debug (1.1 GB). The generator is about
  4,400 lines. Both are the next things to shrink.
- Done: a third review round of the generated app (size and build time).
  Measured: the forum library compiles in about 19 s from scratch and
  7.6 s after a one-request edit; wire codecs cost the most compile time.
- Done: a smaller generated app: the forum's `app.rs` from 21,509 to 16,266
  lines, its concept modules from 9,547 to 7,934; the forum library builds
  in about 18.8 s from scratch and 4.8 s after a one-request edit (about
  6.4 s for the whole cargo command). Replay still 410/411; 440 tests.
- Done: the generated app's verification round and polish (445 tests;
  replay 410/411). The generator series is finished.
- Done: the `composition` crate's review fixes and simplification (two
  fresh reviewers; seven correctness fixes, one record per call site,
  shared ordered evaluation). The forum's flow tree lost eleven impossible
  faults and reply errors. Source 8,947 to 9,280 lines (the fixes cost more
  than the simplifications saved). 465 tests.
- **The second milestone is done:** the language, the engine, and commons'
  forum (410 of 411 fixture steps; the one left is commons' own fixture
  bug), with the comparison in [forum-before-after.md](forum-before-after.md).
- Next milestone: the lead designer's choice (persistence, an HTTP
  transport with TypeScript types, the outside world, the PR replay, or
  benchmarks against commons).

## Ideas for later (recorded 2026-12-07, not in this milestone)

- **Replaying a commons feature.** Check out commons from before a feature
  was added, take the pull request that added it, and implement the same
  change in both commons and the new version; compare the backend changes.
  The frontend stays the same for both; later, the engine generates the
  frontend's client (an HTTP transport with TypeScript types).
- **Performance against commons.** Benchmark the current commons against the
  new version, for example loading a forum with 500 students and many posts.

## After the first milestone

Compositions, then the server. Until
compositions exist, a flow runs only what a test writes inside
`store.flow(…)`: there is no action registry and no reactions. A Rust-only
reaction API as a stepping stone was considered and deferred (2026-12-06):
the registry and reactions come with the composition language.

The earlier design draft, before the piece-by-piece restart, is kept in
[../archive/first-draft-design.md](../archive/first-draft-design.md) for
reference. Several of its engine ideas (transactions per flow, optimistic
concurrency, planning reads, write-ahead log) will come back when those pieces
are decided.

## Third milestone: the HTTP transport (started 2026-12-07)

Plan: [07-http-transport.md](07-http-transport.md) (advisor rounds 24 and
25; approved, `POST` only). Steps: 1, identity spelling `~`, wire shapes,
and a generic registry (`engine::Request<A>`, `engine::Served`): done.
2, the `transport-http` crate, and its first review's fixes (bounded
connections, non-blocking logs, numbers JavaScript holds exactly, failures
after commit, startup checks): done (about 1,830 lines; 35 HTTP tests). 3,
the generated `client.ts`: done (forum and Blog snapshots, `tsc --strict`,
a live Bun test). 4, the forum served: done; commons' 411 fixture steps
replay over real HTTP, 410 match (the commons fixture bug asserted). 508
tests. The second, whole-transport review's fixes: done (cookie clearing,
a dead writer stops the server, response write deadline, decoded-input
budget, browser-stable paths, the client checks answers, capped faults;
42 transport tests; 517 in all; the transport about 2,500 lines with the
client generator). Third and fourth review rounds fixed (Astra and Opus;
Sol was blocked by its provider's safety filter): plain integers checked on
raw text, cookies read as bytes and cleared only by clearing requests,
canonical origins, the client strict on replies (status, media type, UTF-8,
duplicate fields, sets) but tolerant of added fields, exits that never wait
on stderr, bounded failed `after` runs, the proxy's idle timeout below the
server's. **Both reviewers HAPPY (2026-12-08): the transport milestone is
done.** 527 tests; the forum replay 410/411 over HTTP, strict on all 370
answers; the generated forum client passes `tsc --strict`. Then fresh GPT reviews until happy. Also done: `crates/examples`
renamed to `crates/codegen-tests`.

After it, for a forum a class can use: persistence; then accounts by
invitation (commons' Inviting, outside the forum port), mail delivery and
timers (the outside world: also reclaiming expired sessions); then adapting
commons' frontend (`api.ts`). Found by the third transport review, for the
forum itself: its reads answer without a session (commons' HTTP edge
required sign-in for all but login, setup, and accepting an invitation;
the language has no app-wide guard, so each request would check it: a
decision for the lead designer); feed and thread reads need paging and a
post size bound; disabled setup should not run password hashing.

## Fourth milestone: persistence (started 2026-12-08)

Plan: [08-persistence.md](08-persistence.md) (advisor round 26; approved
with every recommendation: additive changes between runs, backups while
running, one sync per writing flow, the newest valid snapshot; persistence
belongs to the app through the engine's `Journal` trait, not to any
transport). Steps: 1, the engine side (change sets, rows as `Value`,
snapshots and loading with a full promise check, schema descriptions and
compatibility, the `Journal` trait, an in-memory journal, the shared JSON
codec): done (540 tests; the forum's journal rebuilds equal the live state
at all 411 fixture steps; restarts at 49 points answer as an uninterrupted
run; the engine's one dependency, `serde_json`, for the shared JSON codec).
2, the `persistence` crate (files, frames, lock, recovery, snapshots,
inspection, crash-point tests, typed journal errors): done (558 tests). 3,
the forum on a data directory: done (kill tests, the HTTP replay across 49
restarts, a million change sets in 2.87 s; numbers in the plan). The first review of steps 1 and 2 (Astra, Sol)
found two release blockers (a damaged middle frame truncated with the
frames after it; an acknowledged write that made the store refuse to
reopen) and lossy round trips: fixed (format v2; 583 tests; the 300-kill
soak verified 1,443 acknowledged writes). The second review (Astra, and
Opus in place of Sol, whose provider flagged the review) found counters not
saved for identities stored elsewhere, zero-filled crash tails refused, and
identity kinds unchecked before writing: fixed, with the fault model stated
(595 tests; 150 kills verified 725 acknowledged writes). The third review:
Opus HAPPY; Astra found two upgrades that changed stored meaning: fixed
with a structural compatibility check, added constraints checked on
start, and explicit store creation (format 3; 604 tests; 150 kills and 233
snapshots verified 1,299 acknowledged writes, 163 live backups restored).
Running: a fourth, verification round (Astra, Opus); in parallel, the
one-to-one benchmark against commons for the lead designer's group
meeting. The fourth round (Opus HAPPY again) and three short Astra
confirmations found narrower edge cases, all fixed: a snapshot during an
upgrade's first-commit window, aliases rebinding surviving declarations,
identity origins in parameter rows and subsets, and values that would reload
changed (the round trip now compares stored forms before acknowledgement).
The last confirmation found that the round trip must check both typed
equality and the stored form (each alone let a value type through): fixed
(626 tests). The milestone's persistence work is done; unusual upgrades
(combined renames, swapped parameter sources) are covered by refusals and
declared migrations later. 3, the forum with a data
directory (kill tests under load, scale). Then fresh reviews until happy.

## Fifth milestone: group commit and parallel reads (started 2026-12-08)

Approved by the lead designer to build overnight; parallel writes are for a
later discussion. Plan: [09-group-commit-and-parallel-reads.md](09-group-commit-and-parallel-reads.md)
(advisor round 27). Steps: 1, group commit: done (634 tests; 1,650 kills verified 70,249
acknowledged writes and 16,966 released reads; alone it gave only 5.5% more
throughput at 1.44 writes per sync, because reads still ran one at a time
on the writer between writes). 2, parallel reads: done (641 tests; a
300-kill soak verified 14,681 acknowledged writes and 16,305 released reads;
at 100 users, 245 to 351 req/s on one core and 247 to 382 on four, read p99
214 to 49 ms and 203 to 40 ms; write p99 rose, 230 to 533 ms and 219 to 783
ms, mostly from one burst at the start of the window while writes were
synced about two at a time; now 64 writes or 10 ms). 3, a fresh review
round of both: two reviewers found a time-order race, a torn-batch
recovery refusal, `after` runs missed by a follow-up read, and three
smaller faults; fixed (b572862d, journal format v4, 660 tests; decisions in
09, "After the review"); the re-review found three more (what a client
hears when the server stops with its answer waiting, the clock after a
restart, a silent default), fixed in b29b36b4 (666 tests); both reviewers
HAPPY; 4, the benchmark rerun: done (344 req/s on one core, 380 on four,
against commons main's 17 and 24; [forum-comparison.md](forum-comparison.md)
4b), which showed that each reply journals the whole order of the forum's
posts (67 KB), so the single writer is now the limit; 5, the slides
updated (2, 13, 14, 16, 17, 18, 20). Next: journal order edits, not whole
orders (advisor round 28; [task](tasks/order-edits.md)): done (11c36eda,
cd3cc544, and the review's simplification; format v5, 678 tests; both
reviewers HAPPY; a reply's change set 90 KB to 4.6 KB; 501 req/s on one
core, write p99 54 ms; checkpoints at this rate from ~180 to ~14 an hour;
forum-comparison 4c); slides updated. Still growing with the data,
to decide later: rows with collection fields are rewritten whole, and mail
and notification history is kept without limit (9.5 MB and 2.3 MB of the
benchmark store).

## Direction after the fifth milestone (decided by the lead designer, 2026-12-08)

The forum was a measuring stick, not the product: forum-only work (its
missing commons features, adapting commons' frontend, invitations as a
forum feature) is out of scope. Next steps are general engine work, each
to be designed with the board before it is built:

1. **Effects outside a flow:** timers and outgoing messages, and the
   delivery promise a crash leaves (at most once or at least once).
   *Decided 2026-12-09 with the board (round 29):* effects are concepts
   with drivers; an action records the intent as a row, a driver acts only
   on durable rows and reports back in a new flow. No new SSF syntax for
   now: time is a library concept `Timing [Subject]` with a driver, not an
   engine feature. No engine-wide delivery guarantee: each concept's stages
   state it (at least once with a stable idempotency key, or an attempt
   recorded before sending with a visible Unknown outcome); retries and
   giving up are concept state. A due flow gets the writer's clamped `now`;
   missed one-shot timers fire once, late; tests step time explicitly.
   After round 30: drivers are in-process transports that deliver ordinary
   requests, and each transport serves only the requests it lists
   ([design](10-effects-and-drivers.md), [task](tasks/drivers.md)).
   Built and reviewed 2026-12-09: the forum expires sessions through
   `Timing` and delivers mail through a driver; concurrent mail delivery
   ([task](tasks/mail-concurrency.md)) built 2026-12-10, keeping up with
   the benchmark's mail.
2. **Safe retries and offline creation:** request keys and temporary
   references (`../ssf/discussion.md`, "Identities and the wire").
   *Decided 2026-12-09 with the board (round 31):* request keys now
   ([design](11-request-keys.md), [task](tasks/request-keys.md));
   temporary references wait for a real offline client. Built and reviewed
   2026-12-10.
3. **App-wide rules and paged views in the language:** a check written
   once for an app (sign-in), and views that page through large
   collections.
4. **Storage that stays small and never pauses:** rows with collection
   fields journaled as edits, retention for history, snapshots that do not
   stop writes; declared migrations for changes that are not additive.
   *Decided 2026-12-10 with the board (round 32):* declared migrations first
   ([design](12-migrations.md), [task](tasks/migrations.md)), since a
   restructured concept otherwise loses its store; collection fields stay
   whole rows until a workload shows them growing. Tables give memory
   back by page ([task](tasks/paged-tables.md)): the request-keys review
   found every table with churn keeping a slot per identity ever used.
   Built 2026-12-10: a million insertions and removals with 300 live rows
   keep at most two pages; after removing a pointer hop and walking page
   slices directly, the forum benchmark matches or beats the unpaged build
   at 1 to 100 clients (one core).
   Snapshots are built in the background from the log
   ([design](13-background-snapshots.md),
   [task](tasks/background-snapshots.md); round 33). Built and reviewed
   2026-12-10: the longest writer pause during a snapshot went from 1.76 s
   to 30 ms on the forum benchmark. No production fingerprint of the live state
   (round 34); instead a test oracle compares live and replayed state in
   every persistence test and catches nine injected replay faults (built
   2026-12-10).
   A seq keeps its order as spaced tags in memory and journals edits by
   identity (journal format v6), so lookups by a field or a stage on a seq
   answer in its order without a scan ([task](tasks/seq-order.md); built
   2026-12-10).
5. **Parallel writes:** only once a workload needs them (one writer serves
   the forum benchmark at 501 req/s on one core); to discuss.

The forum stays as the benchmark and the end-to-end test.
