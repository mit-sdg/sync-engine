# Request keys: safe retries

A request key lets a client retry a write when it loses the answer. An
eligible keyed write records its outcome in the same commit as its
writes. A matching retry gets the recorded outcome without running the
request again.

## The key

Send the key in the HTTP `Idempotency-Key` header. The format is
`<issued>.<nonce>`. The issue time is a plain unsigned integer in
milliseconds since the Unix epoch. The nonce represents 16 to 64 random
bytes in hex, with two digits per byte. The writer validates the issue
time against its clamped clock. The default retention is 24 hours.

| Code | Status | When it applies |
| --- | --- | --- |
| `RequestKeyInvalid` | 400 | The header is malformed or repeated, the key is more than five minutes in the future, or the write does not accept keys. |
| `RequestKeyExpired` | 409 | The issue time is outside retention or the record is missing and the issue time is at or before the persisted pruning cutoff. |
| `RequestKeyReused` | 409 | The key matches a stored record for a different address or input. |

Read-only requests ignore the header. Writes whose answer shape contains
a credential cannot take a key, since that would record the credential
in the journal. HTTP cookie-issuing routes also reject keys. Drivers
deliver requests without keys.

Keys are global. Treat the key as a secret because it and a matching
input let the caller retrieve the outcome without the original session.
The fingerprint covers the address and the decoded, re-encoded input,
excluding the cookie-bound session field. Canonicalization sorts object
fields and set items while preserving list order. A request that requires
a cookie can replay a matching record with no cookie. If there is no
record, that request still requires a session.

## The record

The app's Requesting state keeps the SHA-256 hash of the key and a
fingerprint of the request bound to the raw key. It also keeps the
outcome, issue time, and record creation time. The journal holds the
hashes and the outcome. Binding the fingerprint to the raw key prevents
using the journal alone to check guesses about an input.

The writer checks for the record before running the write flow. Two
concurrent requests with one key reach the lookup in writer order. A
matching replay waits for the record to become durable and sets
`Idempotent-Replayed: true`. It skips execution of the request and
does not queue its reactions again.

An `answer` or `commit error` becomes a record when the flow commits.
A refusal or fault leaves the key available for a later attempt. The
outcome limit is 64 KiB. A larger result faults the flow and rolls it
back. A request with no key skips lookup, hashing, and recording.

Each fresh keyed commit can prune up to two expired records in issue
order. The same commit advances the pruning cutoff to the greatest
issue time it prunes. Snapshots and recovery retain records and the
cutoff, so a pruned key cannot run again if it becomes young enough
under a different retention setting.

## The client

The generated client makes a key for an eligible write unless the caller
supplies one. `createRequestKey()` lets a caller store a key with an
offline write before its first send. For an eligible write the client
makes up to three attempts with the same key when fetching or reading
the response fails. An abort stops retries. `NetworkError` and
`InvalidResponse` carry the key, when present, for a later retry.
The client exposes the server's replay marker as `replayed: true`.

After `RequestKeyExpired`, check what happened before using a new key.
Serve the generated client against a server that supports request keys.
A server that ignores them can execute an automatically retried write
twice.

## Restoring a backup

Records committed after the backup point are absent after restore.
A matching retry can run again if its key is still valid. Identities
issued after the backup point can also be issued again. See
[Restoring a backup](10-effects-and-drivers.md#restoring-a-backup).

## Open questions

An offline client may need temporary references for dependent writes.
It can first try sending each write with its own key and substituting
the identity from the answer into queued requests that depend on it.
If that proves insufficient, consider a batch with temporary references
and one flow, key, and outcome per request.
