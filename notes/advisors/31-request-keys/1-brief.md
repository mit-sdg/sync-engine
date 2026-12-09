# Round 31: safe retries and client-side creation

Answer only, no edits. You may read the repository at /home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon
(branch rust-engine). Background: `notes/ssf/08-identities.md` ("Deferred": creating members on the client,
and retries), `notes/engine/07-http-transport.md` (outcomes; `"committed": true`; "never retry a write
blindly"), `notes/engine/09-group-commit-and-parallel-reads.md` (the release rule), `notes/engine/08-persistence.md`
(what a commit journals), `notes/engine/10-effects-and-drivers.md` (drivers deliver ordinary requests), and
`notes/compositions/02-language.md` (requests are transport-neutral).

## Where we are

A request is one flow: it answers, is refused (nothing kept), ends with `commit error` (writes kept,
`"committed": true`), or faults (nothing kept, a trace id). An answer is released only once everything it
saw is durable. A client that loses the connection after sending a write cannot tell whether it committed,
so today the documentation says never to retry a write blindly. Identities are chosen by the engine, never
by callers, are opaque, and are never reused. Nothing yet lets a client create something while offline (or
optimistically, before the answer) and refer to it in later requests.

## The question

How should a client **retry a write safely** and **create members before the server answers**, so that a
retry never applies a write twice, a client's temporary reference maps to exactly one real identity, and
callers still never choose identities?

## A starting proposal

- **Request keys.** A write request may carry a key (a value the client makes unique, for example random
  bytes), through the transport (an HTTP header). The first run records `(scope, key) -> answer` in the same
  commit as its writes; a retry with the same key and the same request answers the recorded answer without
  running again. A refused or faulted run records nothing (nothing was kept), so a retry runs again. Keys
  are kept for a retention period.
- **Temporary references.** A request that creates a member may receive a client-chosen temporary
  reference where an identity input would go (for example `parent: "tmp:7"` for a post created earlier in
  the same offline batch); the answer, and the recorded answer for a retry, carry the mapping from each
  temporary reference to the real identity.
- Nothing in SSF or the composition language changes; it is the engine and the transports.

## Please answer

1. **Request keys:** the scope of a key (per session, per client installation, per signed-in user,
   global?), what "the same request" means (address plus input hash?) and what a mismatch answers, a retry
   that arrives while the first run is still in flight, retention and storage growth, and what drivers
   should do (they already claim).
2. **Temporary references:** are they needed now, or are request keys enough for a first version? If
   needed: where may a temporary reference appear, how is it resolved across several requests of an
   offline batch (one flow per request, a batch as one flow, or ordered requests each with a key), and what
   a client sees when an earlier request in the batch was refused.
3. **The wire:** what the client protocol and the generated `client.ts` must carry, so the protocol does
   not have to change later when offline creation arrives.
4. **The engine:** where the records live (an engine-owned table journaled with the commit?), how they
   meet the release rule, group commit, snapshots, and recovery, and the cost on the forum benchmark.
5. **The smallest first step** and the tests that would convince you; what would make you unhappy.
