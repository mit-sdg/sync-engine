# Request keys: safe retries

Decided 2026-12-09 with the advisory board (round 31), for the lead designer
to comment on. Nothing here changes SSF or the composition language.

## The problem

A client that loses the connection after sending a write can't tell whether
it committed, so today it must not retry. A **request key** makes a retry
safe: the first run of a keyed write records its answer in the same commit as
its writes, and a retry with the same key gets that answer without running
again.

## The key

- The client sends it with the request, outside the input (HTTP:
  `Idempotency-Key`). It is `<issued>.<random>`: the time the client made it
  (milliseconds since the epoch) and at least 128 random bits. The server
  stores only a hash of the whole key.
- **Global scope.** Holding the key is what lets a client see its answer, so
  keys aren't tied to a session (an offline client often signs in again
  before it retries) or to a user (the engine doesn't know who is signed in;
  sessions belong to the app).
- **The same request** is the same address and the same canonical decoded
  input (the session cookie's input left out). A key reused for a different
  request answers `RequestKeyReused` without running.
- **Expiry is in the key.** A key issued longer ago than the retention period
  (24 hours by default, a setting) answers `RequestKeyExpired` without
  running, whether or not its record still exists, so pruning can never turn
  a late retry into a second run. A malformed or too-short key, one issued
  more than five minutes in the future, or a key on a request that doesn't
  take one answers `RequestKeyInvalid`.
- **Requests whose answer carries a credential** don't take keys: a
  recorded answer would put the token in the journal. They are safe to
  repeat anyway. Which requests these are is a fact of the types, not of a
  transport's configuration: a value type declares itself a credential (as
  `Token` does), and a request whose answer contains one refuses keys
  however it is exposed (decided after the review, 2026-12-10). Read-only requests ignore keys.
  Drivers don't use keys; their claims, leases, and repeatable reports
  already make retries safe.

## The record

- Records are state of the built-in Requesting concept: the key's hash, the
  request's fingerprint, the recorded outcome, and when it was made. A record
  is written in the request's own change set, so it is durable with its
  writes, kept in snapshots, and replayed on recovery with no new machinery.
- **The lookup happens in the writer when the flow starts,** never at the
  transport's edge. Two identical sends at the same moment queue one after
  the other; the second finds the record. A replay's answer is held by the
  release rule until the record is durable, and it never runs reactions or
  queues `after` runs again.
- **What is recorded:** an answer, and a `commit error` (its writes were
  kept). A refusal or a fault keeps nothing, so a retry runs again. A replay
  answers exactly what the first run answered, in the same shape, and is
  marked out of band (HTTP: an `Idempotent-Replayed: true` header), so a
  client never handles two shapes for one request. A recorded answer is at
  most 64 KB, checked while it is encoded; a larger one faults (such a
  request shouldn't take a key).
- **Pruning** rides on keyed writes: each one also removes up to two expired
  records, oldest first, in the same change set. No timer is needed, and
  records stop growing when keyed writes stop.
- A request without a key pays nothing: no hashing, no record.

## The client

The generated `client.ts` makes a key for every write call, retries a network
failure with the same key a bounded number of times, and accepts a key from
the caller (for queues kept across reloads). After `RequestKeyExpired` the
client must check what happened before trying again with a new key. When
its retries end without an answer, the failure carries the key, so the
caller can retry with it rather than start a new write.

A client must not be served against a server older than itself, and a
deployment must not roll back across request keys while such clients are
active: a server that ignores keys would run a retried write again. The
engine runs one process at a time, so there is no mixed-version window.

## Measured (2026-12-10)

Single core, forum benchmark: a keyed write journals about 400 more bytes
(2,965 against 2,568 per sync) and costs no measurable CPU (5.4 against 5.5
ms per write with syncs bypassed); request rates are within noise. One
client's write p99 is dominated by disk sync: with mail delivery on, keyed
writes saw more of its tail (median p99 77 against 39 ms, while mail's file
syncs compete); with drivers off, 21 against 19 ms.

## Restoring a backup

Records made after the backup point are gone, so a retry of such a request
runs again; identities handed out after the backup point are reused (see
[effects and drivers](10-effects-and-drivers.md), "First build").

## Not now

**Temporary references** for chains created offline (a post, then a reply to
it, before reconnecting) wait for a real offline client. The first thing to
try then is keeping them in the client: send the post with its key, keep the
answer's identity, substitute it into the reply, and send the reply with its
own key; a refused post blocks the requests that depend on it. A batch
protocol with `tmp:` references (each request its own flow and key; one
outcome per request) is the alternative if that isn't enough. Nothing is
reserved on the wire for it: clients already tolerate added fields.

## Not chosen

- **Keys scoped to a session or a user** (Astra scoped them to the
  principal): the engine doesn't know principals, and a re-signed-in client
  would mismatch exactly when a retry matters.
- **A retry after pruning runs fresh** (Opus): silently runs a committed
  write twice; the issue time in the key prevents it.
- **Pruning by a Timing job** (Opus): works, but needs the app's Timing
  concept in the engine; riding on keyed writes needs nothing.
