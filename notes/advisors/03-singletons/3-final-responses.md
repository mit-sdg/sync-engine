# Advisor responses: singletons, final check

Responses to `ssf-01c-singletons-final.md`, saved verbatim from each advisor's final reply.

---

## Opus 5.5

**Accept with one change.**

**The change:** soften item 4. Making plain singletons impossible to clear does guarantee that the singleton itself always exists. It does not guarantee the promises on fields inside it. If a singleton holds `a Resolved Note`, or something covered by a containment sentence, a request can still break that promise later, for example when the note leaves Resolved. Item 4 should say that the singleton's *existence* can fail only at startup, not that "the must-exist check can fail only at startup."

**A wording fix:** "values that a person enters later" is narrower than what `optional` is for. It also covers values that can be removed again, like the final policy example from 1b, which can be undone. The rule of thumb already gets this right, so define `optional` by the rule of thumb rather than by "a person enters it."

**Serious remaining concern: rolling deploys.** If several processes start at once, each runs its own `started` flow. Each may read different deployment values. Each may also commit while older processes are still serving requests. Writes that last until the next restart need a rule: one startup commit per deploy, and conflicts handled by the ordinary transaction retry. Deciding that rule should happen before the design is treated as finished.

---

## GPT-6.2 Astra

---

**Accept with a change.** Restore the rule for plain singletons whose fields can all be absent or empty. During startup, if a singleton is missing, apply its Rust starting value if supplied. Otherwise, if empty fields satisfy its declaration, create it in that state. A Blocklist containing a set of Words then starts empty without boilerplate. Terms still needs a starting value or a startup action because its Allowance is required.

The serious remaining concern is rolling deployment. An old process could restart after a new one and overwrite Terms with the old deployment’s values. Serializing startup transactions alone still permits that order. Before supporting overlapping versions, define which deployment may write startup-owned settings.

---

## Fable 5.2

**Accept.**

Dropping `installed` is the right call, and items 2 and 4 close the upgrade and request-time holes I raised.

One serious concern remains: **a required field added to a singleton that already exists.** Suppose version 2 adds `a PerItemLimit` to a stored Terms. Item 2 does not fire, because Terms is not missing, so startup fails on the incomplete member. A `started` reaction repairs it for deployment-owned values. A concept-owned singleton has no repair path: filling from the starting value would have to overwrite the whole member and lose edits. This is really schema migration, and sets have the same problem, so I would not solve it here. But the proposal should say that item 2 covers missing singletons, not missing fields, and the startup error should distinguish "missing" from "incomplete after an upgrade".

A lesser point: the rolling-deploy question is now sharper than "left open" suggests. Because `started` overwrites on every process start, a new instance can change Terms under an old instance mid-deploy. That is fine to defer, but record it as a known hazard of deployment-owned values.
