# Group commit and parallel reads

An answer waits until every commit its flow could observe is durable.
The HTTP server runs one writer and a pool of readers. Readers can use
committed state while the writer syncs the journal. The release rule
keeps those answers consistent with what can be recovered after a crash.

## Group commit

The writer runs one writing flow at a time under exclusive access to the
app. When the flow changes stored state, the app appends a change set
and advances its committed sequence. A sync makes the appended prefix
durable. Direct app calls use immediate commits by default. The HTTP
writer switches the app to grouped commits after startup.

The writer checks the batch at flow boundaries. It syncs before waiting
for more work, or when a backlog reaches either configured limit. The
defaults are 64 unsynced commits and 10 ms since the writer first saw an
unsynced commit in the batch. Pending `after` runs count as waiting work.
The writer takes shared access during sync, so readers can keep running.
A segment rolls over at a durable boundary, which keeps a batch in one
segment. [Persistence](08-persistence.md#the-fault-model)

## Parallel reads

The generated registry gives read-only requests an entry point on `&App`.
The composition checker marks a request as writing if it can call an
action, directly or through views. An action can change state, trigger
reactions, or record `after` runs. Generated read paths use shared access
to state. The read guarantee assumes hand-written concept and computation
code respects that boundary. A trace counter and fault records support
concurrent reads.

Reader threads take shared access through a whole-app `RwLock`. A reader
passes through a mutex before taking the read lock. The writer holds that
mutex while waiting for exclusive access, which stops new readers at the
mutex until the writer has the app lock. The default pool size is the
available parallelism minus one, with a minimum of one reader thread.

Under the app lock, the worker takes the flow's time from a shared clock
that stays at least as high as the recovered and last committed time.
Readers take only the time. The HTTP reply uses the same clamped time.
The writer also takes a seed for writing flows and `after` runs.

## Answer release

Each answer has a watermark, the highest sequence it waits for. A reader
captures the committed sequence under shared access before running its
flow. On the writer, the watermark is the committed sequence after the
request and any pending `after` runs it drains. A refusal or a fault can
reveal an unsynced write, so its answer follows the same rule. A cached
request-key reply takes the existing committed sequence and skips the
drain. [Request keys](11-request-keys.md)

The writer releases the app between `after` runs. A concurrent reader can
see state between runs. A client that gets the answer to the originating
request can read the runs' committed changes in its next request.
`WriterHandle::run` uses the same drain and waits at a durability barrier.
`WriterHandle::run_shared` runs on the writer under shared access after a
sync. App worker threads cannot wait on the writer handle.

One mutex protects both the durable sequence and the pending answers.
Registering and advancing under that mutex lets an answer release
immediately if its watermark is already durable. A pending reply waits
outside the app lock and reader pool.

## Failure and shutdown

A failed sync stops the writer and permanently disables normal answer
release. If the server stops with an HTTP reply waiting, the transport
returns a 500 when it has no recorded commit sequence for the request.
If that sequence is already durable, the 500 includes `"committed": true`.
If durability is unknown, the connection closes so the client sees an
unknown outcome.

The writer drains pending `after` runs before accepting work at startup.
If a run can neither finish nor record its failure, the server stops with
the reaction, run, and fault. The same failure stops a serving writer.

On clean shutdown, the server stops accepting connections, gives drivers
time to finish their shutdown work, and closes the app queues. The writer
drains admitted work and `after` runs, syncs the final batch, and finishes
the journal while the live state is available for snapshot repair.
[Background snapshots](13-background-snapshots.md)

## Durability tests

The transport tests pause or fail sync after a reader observes an unsynced
deletion. The Tasks paused-sync test kills the process while a task
addition is held back from the file journal. It checks that any reads
that completed during the pause match the recovered task list.
An ordinary process kill leaves the operating system's page cache intact.

## Open question

A separate sync thread could overlap writes with syncing if the writer's
time in sync becomes a throughput limit.
