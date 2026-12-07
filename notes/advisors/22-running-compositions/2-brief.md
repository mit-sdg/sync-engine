# Advisor round 22, round 2: confirmation

Your round-1 answers (all NOT HAPPY, all close) are in `1-responses.md`.
`notes/engine/06-running-compositions.md` is now revision 2 and answers them:
concept structs by convention with a compile-time assertion, `crate::Computing`
for computations; per-instance state and action functions; `App::start`
combining construction and startup, with an entropy source; the action-call
function with `Call::{Done, Refused, Aborted, Faulted}`, savepoints and
`faulted()` as engine operations, `State::tx(&self)`, query wrappers checking
membership, views returning `Result`; `commit error` committing through the
promise checks; `after` runs as a generated per-app payload in a seq,
recorded on success before descending, deleted when done, failed runs kept
with trace ids, run by `run_after`; no stored Requesting; `Wire` with a
context, stable origin names on the wire, ordered objects, decimals as text,
absent versus null; the flow tree as a tracked snapshot; the fixture harness's
placeholders and fixed clock; the first acceptance slice.

Send back, in under 250 words: anything that must still change, and
**Verdict: HAPPY** or **NOT HAPPY**.
