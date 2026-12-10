# Persistence

**Status: approved by the lead designer (2026-12-08).** From advisor round
26 ([../advisors/26-persistence/](../advisors/26-persistence/): Opus 5.5 and
GPT-6.2 Astra; Gemini 4 Neon could not answer, its sign-in had expired).
Where the two agreed, the design is theirs; the four places where they
differed were decided by the lead designer, who took every recommendation:
additive changes between runs, backups while running, one sync per writing
flow, and the newest valid snapshot.

## What it is for

Today every app lives in memory: a restart, a deploy, or a crash loses every
account, post, and session. Persistence makes each committed flow durable
before its answer is sent, and rebuilds the app's state when it starts. The
bar is the transport's: **no acknowledged write is ever lost or half
applied, and a crash at any moment leaves data that loads.** The scale it is
designed for: one machine, one process, a course forum (hundreds of users,
thousands of posts a term); the state fits in memory, as it does now.

## The story of one write

1. A request arrives; the writer thread runs its flow in memory, as today.
2. At commit, the engine hands over the flow's **change set**: the new
   value of every row, singleton, and subset membership the flow touched,
   the rows it removed, the identity counters it advanced, and the pending
   or finished `after` runs it changed. Indexes are not saved; they are
   rebuilt on load. A failed or faulted flow has no change set.
3. The app's **journal** appends the change set to the **log** as one
   checksummed, sequence-numbered record, and syncs it to disk.
4. Only then is the answer released. A read that changed nothing needs no
   sync.
5. A deferred `after` run is one flow like any other: its effects and its
   removal from the pending queue are in the same record, so a restart
   never runs it twice.

If writing or syncing ever fails, the writer stops and the server exits
(as a dead writer does today): after a failed sync the operating system may
have dropped the data, so retrying is not safe. The supervisor restarts the
process, which reloads from disk.

## Why changes, not commands

The log records **what changed**, not **what was asked** (the request, its
time, its seed). Replaying changes needs no app code, so a bug fix, a new
reaction, or a compiler upgrade cannot rewrite history on the next start;
starting is a plain apply, the fastest kind; secure randomness needs no
recording, since only its results are stored. Each record also carries the
request's name, time, and trace id as metadata, for audits and debugging,
never for replay. The one risk: forgetting a kind of state (a counter, a
stage, a pending run) silently loses it on restart; the replay-equality test
below guards exactly that.

## On disk

A data directory holds:

- `LOCK`: held by the running process (below).
- **Log segments** `log-<seq>`: frames of `[length][checksum][sequence]
  [payload]`, the checksum (CRC32C, written by hand, about 30 lines) covering
  the length and sequence as well as the payload, so a damaged length is
  caught too.
- **Snapshots** `snap-<seq>`: the whole state at a sequence number; each
  snapshot starts a new log segment. Written to a temporary file, synced,
  renamed, and the directory synced.
- Every file's header carries the format version, a **store id** (so a valid
  file copied from another store is refused), and the app's **schema
  description** (every stored set, field, type, constraint, and value
  normalization, by name).

Payloads use the engine's existing wire encoding (`Value`, the same JSON the
transport speaks: name-keyed rows, stable origin names, decimals as text,
plain integers), so the files can be read without the app's code. The strict
JSON reader and writer that `transport-http` already has move into the
engine's wire module, shared by both.

**Snapshots** are taken daily, after every N MB of log, and after any start
that changed the schema. At this scale a short pause is fine: the writer
serializes the state to bytes in memory (tens of milliseconds) between two
flows, and a background thread writes them. Files older than the previous
snapshot are deleted; one older generation is always kept.

## Starting

1. Take the lock.
2. Load the newest snapshot whose checksum passes (if it is damaged, the
   previous one, then replay the longer log after it).
3. Replay the log segments after it, checking that sequence numbers run
   without gaps.
4. **Check every promise over the whole state** (not only what changed):
   affordable at this scale, and it catches engine bugs and bad changes.
5. Start the app. A brand-new store publishes its creation and its first
   startup flow as one record.

**When something does not load:**

| Case | What happens |
|---|---|
| Damage only in the last record of the last segment (cut short, bad checksum) | It was never acknowledged: truncate it, log a warning, continue |
| A bad record followed by good ones, or a sequence gap | Refuse to start, naming the file, offset, and sequence number; never repair automatically |
| A file from another store | Refuse (the store id differs) |
| A promise broken after loading | Refuse, listing the violations |
| A schema different from the app's | The rules in the next section |

Truncating a torn tail is the only repair the system ever makes on its own.

## Changes to the app between runs

Every file records the schema it was written with; a start compares it with
the app's.

**Decided (1): what version one accepts: (b), additive changes.**

- **(a) Exact match** (Astra): any change in stored shape refuses to start
  with a precise message, until declared migrations exist. Simplest, but
  even adding an optional field needs the migration feature first.
- **(b) Additive changes** (Opus): accepted are a new concept, set, subset,
  or singleton; a new optional field (absent on existing rows); and renames
  of a set or field through declared aliases (the same mechanism identity
  origins already use). Refused, with a precise message: a removed field or
  set, a new required field, a type change, a changed normalization, a
  unique key added over existing duplicates (the full promise check lists
  them). A start that accepted a change writes a fresh snapshot before
  serving, so no log segment spans two schemas.
- **Recommendation: (b).** Without it, every small feature is blocked until
  migrations are built. Declared migrations (Rust functions from old rows to
  new) come later, for what (b) refuses.

Pending `after` runs whose payload no longer decodes refuse the start, never
dropped; the remedy is to let the old server drain before deploying
(graceful shutdown already finishes pending runs).

## One process at a time

The running process holds an exclusive operating-system lock on `LOCK`
(`File::try_lock`, in the standard library), taken before anything is read
and released by the system if the process dies, so a lock is never left
stale. A second process is refused with a clear message. Deploys are
therefore **stop, then start**: a few seconds of downtime, no rolling
deploys; start-up time is measured, since it is that downtime. The data
directory must be on a local disk (locks and syncs over network file
systems are unreliable).

## Backups and inspection

**Decided (2): how to back up: (b), while running, with `verify`.**

- **(a) Stop, copy, verify** (Astra): stop the server, copy the directory,
  verify the copy with the reader, restart. Simple and obviously safe.
- **(b) Copy while running** (Opus): closed segments and snapshots never
  change, and the active segment's torn tail is exactly what starting
  already truncates, so copying the directory while serving is safe;
  `verify` says what is missing. Restoring to a point in time comes almost
  free: `--until <seq>` stops the replay there.
- **Recommendation: (b), with `verify`.**

**Inspection:** a small command reads the files without the app's code:
`dump` (the state as JSON, now or `--until`), `log` (the flows with their
request names and times), `verify` (checksums, sequence, completeness). Data
files and backups hold private data (sessions included): created with
restricted permissions.

## Durability and speed

**Decided (3): when to sync: (a), one sync per writing flow, shaped so (b) can replace it.**

- **(a) One sync per writing flow** (Astra): the writer appends, syncs
  (`fdatasync`, a few milliseconds on an SSD), then answers. Measure before
  doing more.
- **(b) Group commit** (Opus): the writer keeps running flows in memory
  while a log thread writes a batch and syncs once, then releases that
  batch's answers. Later flows may read state not yet durable; that is safe
  because the log is a prefix and a crash loses only flows never answered.
  Under light load it is (a); under a burst it batches by itself.
- **Recommendation: (a) now, shaped so (b) can replace it** (a sign-in
  already costs about 90 ms of writer time, so a few milliseconds of sync
  are not the limit at this scale).

## The crates

Persistence belongs to the **app**, not to any transport: an app started in
a test, from a command-line tool, or behind HTTP is persisted the same way
(the lead designer, 2026-12-08).

- **`engine`** (no input or output, as now): produces an owned **change
  set** for each committed flow, in identities and field names (never
  vector positions); exports a snapshot of the whole store and builds a
  store from a snapshot plus change sets; describes its schema and checks a
  stored description for compatibility. It defines a small **`Journal`
  trait**: at each commit the app hands the change set to its journal and
  waits until it is durable; at start the app loads from it. The engine only
  calls the trait.
- **`persistence`** (new): implements `Journal` with files: the lock,
  recovery, appending and syncing records, snapshots, and the inspection
  command. One public entry point. Tests may use an in-memory journal.
- **The app is started with or without a journal** (`App::start(…,
  journal)`); without one it behaves as today, in memory.
- **`transport-http` knows nothing about persistence:** its writer thread
  runs requests on whatever app it is given (it exists to serve many HTTP
  clients one at a time, an HTTP concern). Faults and traces stay out of the
  data log (they changed no state): best effort, to stderr or a trace file.

Group commit (option 3b) would later need the code that runs
flows and the journal to cooperate (answers held until their batch is
synced); one sync per flow needs only the trait.

No new dependencies: CRC32C by hand, the lock and files from the standard
library, JSON through the shared wire codec.

**Decided (4): finding the current snapshot: the newest valid one.** Either the newest
snapshot whose checksum passes (Opus), or a small manifest file naming the
current snapshot and log, replaced atomically (Astra). Recommendation:
Opus's (one fewer file to keep consistent), unless you prefer the manifest.

## Tests that prove it

- **Replay equality:** after every one of commons' 411 fixture steps, a store
  rebuilt from the files equals the live one (counters, subsets, pending
  runs included); a replay with restarts at random steps gives the same
  answers as one without.
- **Crash points:** through a small file-layer seam, cut the last record at
  every byte, and drop writes that were never synced; every load succeeds
  with every acknowledged flow present and nothing half applied. Also crash
  during first initialization, snapshot publication, and old-file removal.
- **Corruption:** flip bits in a middle record and in a snapshot; start-up
  refuses (or falls back to the older snapshot), with a precise message.
- **Without HTTP:** the in-process fixture replay runs against a persistent
  app (replay equality needs no server).
- **Real kills:** run the forum under concurrent load, record every
  acknowledged answer, `SIGKILL` the server at random moments hundreds of
  times; every acknowledged write is there after restart.
- **Changes between runs:** every accepted change loads; every refused one
  has a fixture with its message. **Lock:** a second process is refused.
- **Scale:** a synthetic log of about a million flows starts within a set
  budget (say 2 seconds); snapshot pause and size, and sync latency under
  load, measured.

## After the first review (decided 2026-12-08)

Two fresh reviewers reproduced two ways to break the guarantee; the rules
now say exactly:

- **The tail rule.** Frames are walked by their lengths. The first bad frame
  is a torn tail only if its declared extent reaches the end of the last
  segment; then it alone is truncated. A bad frame with bytes after it, or
  two bad frames, refuses to start.
- **Every acknowledged change set reloads.** A committed row's identity is
  always within the durable counter: the change set carries the counter it
  needs, or the write faults before acknowledgement (an identity never
  allocated).
- **Every stored value round-trips exactly** (present-but-null apart from
  absent; a decimal apart from a string), or the build refuses the field.
- **The compatibility check is exactly the additive rule:** a removed
  unique key, a changed parameter binding, another concept under the same
  instance name, or changed containment is refused; normalization versions
  are scoped per concept.
- **Failed `after` runs are history:** kept as a self-contained summary
  (reaction, payload, error, `now`, `seed`), not decoded against the
  current reactions; pending runs still must decode.
- `verify --expect <seq>` checks a backup against an independently recorded
  sequence.

## After the third review (decided 2026-12-08)

Opus was happy; Astra found two upgrades that started and changed what
stored data meant (a parameter block's identity kind; a stage's defining
field). So:

- **Compatibility is structural.** The schema description records
  everything that bears meaning (the parameter supplying a block's
  identities, the field defining each stage, nested containment, each
  unique key's owning declaration). The stored description, mapped through
  declared aliases, must reappear **identically** in the new one, except a
  classification's values or an identity's allowed origins may grow; new
  declarations are allowed.
- **Added constraints are accepted and checked:** a new unique key or
  containment rule over existing data passes if the full promise check on
  start passes; removing or relaxing one stays refused.
- **A store is created only when asked** (an explicit setting); otherwise a
  missing or empty data directory refuses to start, and every start logs
  whether it created or loaded the store, and through which sequence.

## After the fifth review (decided 2026-12-08)

**What is acknowledged is what reloads.** Before a flow is acknowledged,
every written row, singleton, and pending `after` payload must survive
encoding and decoding unchanged; a value that would come back different
(a value type that normalizes when decoded but not when constructed) faults
the flow instead of changing after a restart. Pending payloads' value types
and normalization versions are part of the stored schema.

## The fault model (decided 2026-12-08, after the second review)

Persistence is built for a **local file system that honors `fsync`**. A
crash (process kill, power loss) can leave the end of the last segment
torn in any way: a frame cut short, a length written without its payload,
a zero-filled or garbage extent. Recovery treats everything from the first
bad frame to the end of the last segment as a torn tail, and truncates it,
**only if no valid frame with a later sequence exists anywhere after it**;
otherwise it refuses, naming the file and offset. Damage to data that was
already synced (media corruption) is outside the model; in the very last
record it cannot be told apart from a torn append, so it is truncated with
a loud warning, and anywhere else it refuses to start.

**With group commit (2026-12-08):** a crash may damage anything appended
after the last completed sync, in any pattern; frames record what was
synced when they were written, and the tail rule follows from that (see
[09](09-group-commit-and-parallel-reads.md), "After the review").

## After the second review (decided 2026-12-08)

- **Every advanced identity counter is saved** with the commit that
  follows (not only for rows of the owning set), and startup and `verify`
  apply one identity rule.
- **Pure extensions are accepted between runs:** a new classification
  value, an identity field or parameter accepting more kinds (every stored
  row stays valid and means the same). **Relaxing a promise stays refused**
  until declared migrations exist: a required field or singleton made
  optional, a removed unique key or containment.
- An encoding failure (nothing written) faults only its flow; an
  input/output failure still stops the app.

## Measured (2026-12-08, release build, ext4)

One million change sets (a 250 MB log) start to HTTP readiness in 2.87 s;
a snapshot pauses the writer 124 ms (written synchronously between flows,
through the same crash-tested path, rather than by a background thread:
simpler, and the pause comes once per 64 MB of log or per day); append and
sync per writing flow 4.8 ms at the median, 8.3 at p95, 17.5 at p99. Kill
tests: 150 `SIGKILL`s under concurrent HTTP load in five runs and a
300-round soak, every acknowledged write read back.

## Not in this version

Declared migrations (Rust functions over old rows), running more than one
process, replication, encryption at rest, compaction beyond snapshots.

## Size

About 1,000 to 1,500 lines across `engine` (change sets, snapshots, schema
descriptions) and `persistence`, plus tests; reviewed until two fresh
reviewers are happy, as the transport was.

## Order edits (decided 2026-12-08, advisor round 28)

Measured on the forum benchmark: a reply's change set averaged 67 KB
(reactions and bookmarks under 300 bytes) because touching a `seq` set's
order recorded the whole order, here every `Conversing.Nodes` id. The log
then filled a 64 MB segment every ~20 s under load, each followed by a
checkpoint (a 14 MB snapshot, about a 1 s pause for writes).

- **A change set records a `seq`'s order as the flow's committed positional
  edits,** in the order they happened: `{id, from, to}`, `from` absent for
  an insert, `to` absent for a removal, `to` an index after removing
  `from` (as the undo log applies them). No coalescing; edits rolled back
  to a savepoint are not recorded. Snapshots keep whole orders. Format v5;
  v4 stores are refused with the recreate message.
- **The check, at commit before acknowledging and again at replay,** costs
  O(k) for k touched identities (applying an edit to the order is O(n), as in
  memory): for each identity touched by a row change
  or an order edit, its presence in the order starts as its row membership
  before the change set; an insert must find it absent, a removal or move
  must find it at exactly `from`, every destination is in bounds; after
  all edits each such identity is present exactly when its row exists.
  This also catches a row created or deleted without its order edit, and a
  duplicate insert. Loading ends with one full check that each order is a
  permutation of its rows.
- **Not now:** a whole-order fallback for large edits (no bulk reorder
  exists), an index from identity to position (a scan is microseconds at
  forum size), orders kept per parent.
- **After review (Astra, Opus):** the creation record is the final order as
  plain inserts; identities in a record are checked against the counters
  as of that record; a checkpoint's orders are checked at the checkpoint;
  opening existing history over populated tables is refused.
- **Next of the same kind, to measure first:** rows whose fields are
  collections are rewritten whole on every touch; history kept without
  limit (failed `after` runs, expired sessions) grows every snapshot.

## Order by identity (decided 2026-12-10)

Replaces the positional edits above ([task](tasks/seq-order.md)). Lookups by
a field or a stage on a `seq` came back in identity order, which matches the
seq only until a member moves, and finding a position was a scan.

- **In memory, a seq's order is `u64` tags.** Appends leave a gap of 2^32;
  when a move finds no free tag, the smallest aligned block of tag space under
  its density threshold is respaced (list labeling after Bender et al. 2002,
  T = 5/4), so a move costs O(log n) amortized. Lookups on a seq, by a field
  or a stage, sort their matches by tag.
- **On disk, edits name members, not positions:** append, move before a
  member or to the end, remove. Tags never reach disk; snapshots keep the
  ordered members, and recovery assigns fresh tags. Format v6; earlier
  formats are refused, with no special message for any of them.
- **A schema transition commit carries only its checkpoint.** Its changes
  were a diff across two schemas that recovery never applied and nothing
  checked; `log`, `dump`, and `verify` show the checkpoint instead.
- **Recovery keeps the first error it finds.** A later checkpoint doesn't
  clear an error found while replaying an earlier record; the start stops
  naming that record. Replay checks each record's identities and order edits;
  row values and the other promises are checked over the final state, as
  before (the writer checked every commit before acknowledging it).
- **Known gap (seq-order review 4):** a promise broken in the final state,
  such as a required singleton cleared by the last record, is reported at the
  replay base instead of at the record that broke it. To fix with the next
  persistence change: remember the last record that touched each row and
  singleton, and name it.
