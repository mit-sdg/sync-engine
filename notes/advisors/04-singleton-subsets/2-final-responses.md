# Advisor responses: singleton subsets, final check

Responses to `ssf-02b-singleton-subsets-final.md`, saved verbatim from each advisor's final reply.

---

## Opus 5.5

**Accept with one change.**

**The change:** limit `try_get()` on *plain* singletons and plain singleton subsets to the startup flow. Calling it anywhere else should be a fault, or it should be generated only in a startup context. As written, it is a general escape hatch. Authors will use `try_get()` "to be safe" in ordinary actions and handle a `None` that cannot happen. That brings back the defensive optional reads the singleton decision was meant to remove. It also blurs rule 1c, which says a read before anything has set the singleton is a fault. For the optional forms, `try_get()` is just the normal read, so keep it there unchanged.

**Serious remaining concern:** `ensureRoot` is only idempotent if startup flows are serialized. Suppose two processes start during a rolling deploy, and both see no root. Each creates a Folder and calls `set`. The second `set` silently replaces the first: the first folder stays behind as an ordinary folder that no longer has the root role, and nothing fails. This is the rolling-deploy question that 1c left open, and here it has a concrete failure. Startup commits need serializable isolation, or a single-startup lock, before this design is treated as finished.

---

## GPT-6.2 Astra

---

**Accept with a change.** Replace “unless the same action marks a new one” with “unless a successor is marked by the time the flow commits.” One action may delete the root and a later reaction in the same flow may select its successor. At commit, exactly one root must exist, it must satisfy containment, and every root-typed field must hold its identity.

The remaining concern is how an implementation-supplied starting value creates a valid member. If every Folder requires a `Name` and every Root Folder must be Shared, marking a new folder as Root satisfies only the cardinality promise. Specify that the starting value supplies the new Folder’s required fields and any required Root-specific fields. Startup must also establish Shared membership before commit. That keeps initialization subject to the same promises as a later change of root.

---

## Fable 5.2

**Accept with two small changes.**

1. **Say "same flow", not "same action".** The sentence "deleting the member always fails at commit unless the same action marks a new one" contradicts the engine's model: promises are checked when the flow commits, so a later action in the same flow can also mark the replacement.

2. **State that `try_get()` exists on every plain singleton, not only on singleton subsets.** It is what makes "seed once from deployment, then editable" writable (`setTermsIfMissing`), so it is the actual replacement for the dropped `installed` event. Brief 1c's record should point to it.

No serious concern remains; two minor notes:

- **The example may teach the wrong choice.** `an optional Final Policy` illustrates the "role disappears with the member" row, but finality is a case where silent disappearance is the wrong outcome. A role like `an optional Featured Recipe` in that row, with `Final` kept for the reference row, would show the distinction better.
- **`try_get()` will show up in ordinary request actions**, where it always returns a value. It is harmless, but worth a line of guidance that it is meant for startup actions.
