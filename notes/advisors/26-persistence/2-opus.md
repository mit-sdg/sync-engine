# Advisor answer, round 26: persistence

## 1. What the log records

**Pick: A, changes.** Each committed flow records the after-image of every row, singleton, subset membership and counter it touched, plus a sequence number. As metadata only, not used for replay, it also records the request name, `now`, and the trace id, for audit and debugging.

- **Why:**
  - Replay doesn't depend on the code. With B, a bug fix or a reordered reaction changes history when it is replayed, and determinism must hold forever, across compiler and dependency upgrades.
  - Replay is a plain apply with no promise checks per flow and no reactions, so it is the fastest way to start.
  - Entropy needs no recording, because only its results are stored.
  - Size is irrelevant at this scale.
- **Why not C:** recording both doubles the formats for no gain. The request metadata gives the audit value of B.
- **Main risk:** a category of state the change set forgets, such as a counter, a stage, a pending `after` run, or an index-only fact. That causes silent loss on restart. The cure is the replay-equality test in question 9, run on every fixture step.

## 2. Durability

**Pick: group commit, with an `fsync` before any answer is sent, pipelined behind the single writer.**

- **How it works:**
  1. The writer runs a flow and hands its change set to a log thread.
  2. The writer goes on running the next flows in memory, but holds every answer.
  3. The log thread writes a batch, calls `fdatasync` once, then releases the answers for that batch.
  4. `after` runs are logged the same way. Anything with an outside effect, such as email, starts only after its flow is durable.
- **Why this is correct:** later flows may read state that isn't durable yet. That is safe because the log is a prefix: a crash loses a suffix of flows, and none of them was answered.
- **Load behaviour:** under low load each batch holds one flow, so this is simply an `fsync` per flow (a few milliseconds on SSD). Under load it batches on its own, with no tuning.
- **Why not async:** answering before the write is durable breaks the bar that no committed write may be lost.
- **Main risks:**
  - A failed `fsync` must be fatal. Don't retry it: after a failure the kernel may have dropped the dirty pages. Kill the writer and let the supervisor restart from disk.
  - A new or renamed file also needs an `fsync` of its directory.

## 3. Format

**Records:** frames of `[len u32][crc32c u32][seq u64][payload]`. The payload uses the engine's existing `Value` encoding, keyed by field name, with stable origin names. Rows are objects, not positional tuples.

- **Why `Value`:**
  - The codec already exists and is tested.
  - It is lossless (decimals as text).
  - Additive schema changes and renames are a matter of names, not positions.
  - A dump tool needs no app code.
  - Parsing a term's worth of JSON takes well under a second.
- **CRC32C:** hand-written, about 30 lines, so no dependency.

**Files:** the data directory holds immutable snapshots `snap-<seq>` and log segments `log-<seq>`.

- Each snapshot starts a new segment.
- A snapshot is written to a temporary file, `fsync`ed, renamed, and its directory `fsync`ed.
- The latest valid snapshot is found by name and checksum, so no separate manifest is needed.

**Taking a snapshot:** at this scale a short pause is fine.

1. The writer serializes the store to bytes in memory, in tens of milliseconds.
2. A background thread writes those bytes.
3. Take one daily, or every N MB of log, and at every start that changed the schema (see question 5).

**Truncation:** delete segments and snapshots older than the previous snapshot. Always keep one older generation to fall back on.

**Main risk:** torn-write handling that is too forgiving. See question 4 for exactly which cases are truncated.

## 4. Starting

1. Take the lock.
2. Load the newest snapshot whose checksum passes. If it is bad, fall back to the previous one and replay the longer log.
3. Replay the segments, checking that sequence numbers are contiguous.
4. Run a full promise check over the whole state, not the incremental one. It is affordable at this scale and catches engine bugs and migration mistakes.
5. Start the app.

**When something doesn't load:**

| Case | What happens |
|---|---|
| Damage only in the final record of the last segment (short length, bad CRC) | It was never acknowledged. Truncate it and log a warning. |
| A bad record followed by valid ones, or a gap in the sequence | Corruption. Refuse to start, naming the file, offset and sequence number. Never repair automatically. |
| Snapshot from a different code version | Each snapshot and segment header carries the schema description. Compare it with the current schema and apply the rules in question 5. |
| Promise check fails after load | Refuse to start, and list the violations. |

**Main risk:** someone adds an automatic repair "just this once". Keep truncating the torn tail as the only repair.

## 5. Changes to the app between runs

**Pick for version one: accept additive changes, accept renames through declared aliases, refuse everything else with a precise message.**

**Accepted:**

- a new concept, set, subset or singleton;
- a new optional field (absent for existing rows);
- renames of a set or field, through the same alias mechanism origins already use.

**Refused:**

- a removed field or set (data would be lost);
- a new required field;
- a type change;
- a unique key added over duplicates (the full promise check catches this and lists the duplicates);
- changed normalization, detected because the normalization version is part of the schema description.

**Later:** declared migrations as Rust functions in the app crate, from old `Value` rows to new ones.

**A start that changed the schema writes a fresh snapshot before taking traffic,** so no log segment ever spans two schemas.

**Pending `after` runs:**

- Payloads are name-keyed `Value`, so additive changes decode.
- If any pending payload no longer decodes, refuse to start. Don't drop it.
- The operator's remedy is to drain before deploying. Graceful shutdown already finishes `run_after`.
- Failed `after` runs stay as state with their failure recorded.

**Main risk:** the alias mechanism drifts between origins and fields. Use one mechanism for both.

## 6. One process at a time

**Pick:** an exclusive OS lock (`File::try_lock`, in std since Rust 1.89) on `LOCK` in the data directory, taken before anything is read and held for the life of the process.

- The OS releases it when the process dies, so there are no stale locks.
- Require a local disk, because `flock` over NFS is unreliable.

**Deploys:** stop, then start, which means seconds of downtime. No rolling deploys. A new process that can't get the lock exits with a clear message (or waits, with a flag). Keep start-up time measured (question 9), because it is the downtime.

**Main risk:** a supervisor starts the new process before the old one exits. The lock turns that into a refused start, not corruption.

## 7. Backups and inspection

**Backups:** closed segments and snapshots are immutable, so a backup is a file copy: the newest snapshot, then the segments in order.

- Copying while the server runs is safe. A torn tail in the active segment is exactly the case start-up already truncates.
- Restore by placing the files in an empty directory and starting.
- Point-in-time restore comes almost free: `--until <seq>` stops replay there.

**Inspection:** a small `store` command that works without the app code, because records are name-keyed `Value` with the schema in each header:

- `dump` prints the state as JSON at the latest point or at `--until`;
- `log` lists flows with their request metadata;
- `verify` checks the checksums and sequence numbers.

It opens files read-only and takes a shared lock, or none if it only reads closed files.

**Main risk:** operators copy only the active segment, or forget the snapshot. Document "copy the whole directory" and make `verify` say what is missing.

## 8. The crate boundary

**`engine` exposes plain, owned data, and does no I/O:**

- `ChangeSet`: built at commit from the undo log's touched entries, as after-images or removals, in declaration order. Each committed flow returns one, including `after` runs. Failed and faulted flows return none.
- `Store::to_snapshot() -> Snapshot` and `Store::from_snapshot(schema, Snapshot)`.
- `Store::apply(&ChangeSet)`.
- `Schema::describe()`, which gives the description and its compatibility check against a stored one.

**The persistence crate's public surface is one entry point:**

- `Journal::open(dir, &SchemaDescription) -> Result<(Journal, Loaded), OpenError>`, where `Loaded` is the snapshot plus the change sets to replay;
- `journal.append(&ChangeSet)`;
- `journal.sync() -> Result<Durable(seq)>`;
- `journal.snapshot(bytes)`.

The transport's writer thread wires `App` commits to the `Journal`, so the core stays pure.

**Faults and traces** are not in the data log, because they changed no state. They go to a separate append-only trace file or stderr, best-effort and not `fsync`ed.

**Main risk:** the change set leaks the store's internals (vector positions, index layouts). Keep it in terms of identities and field names.

## 9. Tests that would convince me

- **Replay equality:** after every one of the 411 fixture steps, rebuild a store from the log and compare it structurally with the live one, including counters, subsets and pending `after` runs. Also replay the whole fixture with a restart at random steps, and check the answers match an uninterrupted run.
- **Crash points:**
  - Inject faults through a small file-layer seam (one trait, justified by tests).
  - Cut the file at every byte offset of the last record, and drop writes that were never synced.
  - For each crash point, loading must succeed with state equal to a prefix that includes every acknowledged flow.
- **Corruption:** flip bits in a middle record or in a snapshot. Start-up must refuse, or fall back to the older snapshot, with a precise message.
- **Real kill tests:**
  - Run the server, drive concurrent requests while the client records each answer it got, and `SIGKILL` at random moments, hundreds of times. Every acknowledged write must be present after restart.
  - Optionally run under LazyFS, a FUSE layer that drops unsynced data, to simulate power loss.
- **Migrations:** each accepted change loads. Each refused change has a fixture with its expected message.
- **Lock:** a second process is refused.
- **Scale:**
  - A synthetic ten-term log of about a million flows: start-up under a set budget (say 2 seconds); measure snapshot pause and size.
  - Measure `fsync` latency and throughput under concurrent load, so group commit is shown to batch.

## One line

On top of the options: put the full schema description in every snapshot and segment header, check every promise on every start, and write a fresh snapshot after any start that changed the schema. Then no file ever needs app code to read, and no log ever spans two schemas.
