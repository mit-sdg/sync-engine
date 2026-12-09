# Round 31 · Opus 5.5 (condensed faithfully from its answer)

**Verdict:** ship request keys now, with Requesting owning the records and the writer checking them;
defer temporary references, but reserve their place on the wire.

1. **Request keys.** Global scope: 128 random bits from the client (shorter refused); possession is the
   capability; store only a hash. Not session-scoped: an offline client often signs in again before it
   reconnects, and its retry would mismatch exactly then. "The same request" is the address plus a hash
   of the canonical decoded input, excluding cookie-bound credential inputs; a mismatch answers
   `KeyReused` without running. An answer and a `commit error` are recorded; a refusal or fault records
   nothing, so a retry runs again. Requests whose answer carries a secret (a session token) refuse keys:
   a recorded answer would put the plaintext token in the journal; they must be safe to repeat anyway.
   A retry while the first run is in flight needs no special case if the lookup is inside the writer at
   flow start (FIFO queue; the retry finds the record; its watermark is the record's sequence; if the
   original faulted, the retry runs). Retention 7 days as a setting; pruning is an ordinary journaled
   flow (Timing can drive it through a server-only request); records capped in size. Drivers need no
   keys.
2. **Temporary references: not now.** Keys suffice for retries and an online optimistic interface
   (provisional item, send with a key, retry until answered, replace the id). For offline chains later:
   ordered requests, each its own flow and key; `tmp:<n>` resolves through an earlier request's key
   record in the same batch; only in identity inputs of the kind created; a request depending on a
   refused one answers `DependsOnRefused`; one outcome per request.
3. **The wire, reserved now:** an `Idempotency-Key` header outside the input; `client.ts` generates a key
   per write call by default (`crypto.randomUUID`), retries network failures with the same key a bounded
   number of times, and accepts a caller-supplied key; `"replayed": true` on recorded answers; reserve a
   top-level `"refs"`. Identity decoding already refuses unknown spellings, so `tmp:` can come later.
4. **The engine:** records in the built-in Requesting concept (key hash, address, input hash, recorded
   reply, sequence, time), written in the request's change set, so durability, snapshots, and recovery
   come for free; group commit and the release rule need nothing new; read-only requests ignore keys.
   Cost: one lookup and one row per keyed write, under 2% expected; measure the change-set size. Restoring
   a backup: records before the backup point stay valid; note it beside the mail key paragraph.
5. **First step and tests:** Keys in Requesting; the header; keys and one bounded retry in `client.ts`;
   pruning; no temporary references. Tests: kill after commit before the answer (same answer, one row,
   including a paused sync); two identical sends at once (one run, two identical answers); different input
   or address (`KeyReused`); refused then retried (runs); committed error then retried (recorded error);
   recovery and snapshots keep records; pruning, then a retry runs fresh; a secret-answer request refuses a
   key; benchmark with keys on and off. Unhappy with: keys checked outside the writer, the record committed
   separately, raw keys or tokens in the journal, session-scoped keys, a `tmp:` form before an offline
   client needs it.
