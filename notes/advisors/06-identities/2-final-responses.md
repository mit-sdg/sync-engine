# Advisor responses: identities, final check

Responses to `ssf-04b-identities-final.md`, saved verbatim from each advisor's final reply.

---

## Opus 5.5

**Accept with one change.**

**The change:** in section 3, cover credentials that must be shown again. A class join code, or a share link that the owner copies again weeks later, cannot be stored only as a hash. Without guidance, authors will either keep the raw code in an ordinary `unique` value field, which has none of the token type's protections (and appears in errors and logs), or regenerate the code every time it is viewed, which breaks codes already handed out. Add a sentence. For example: "A code meant to be displayed again is a separate engine type: stored as entered, rotatable, never printed in errors, and readable only through an explicit query." Or decide that such codes must be regenerated when viewed, and say so.

**Serious remaining concern:** the deferred item on client-side temporary references and request keys has to be settled before the wire protocol is fixed, not after. For a sync engine, creating members optimistically on the client is a core path, not an edge case. The response format must carry the mapping from temporary reference to real identity, and that shape is hard to add later without a protocol version change. The promises in section 1 are compatible with any reasonable design. The open risk is only the order in which the decisions are made.

---

## GPT-6.2 Astra

---

**Accept with a change.** Say that only an owned top-level set or sequence *allocates fresh member identities*. A subset, including a singleton subset, shares each member’s parent identity. A standalone singleton and an owner–member pair introduce no identity of their own. Resolve declared parameters before treating an unfamiliar capitalized name as an opaque value type. Otherwise, “any other capitalized name is a value” would classify Posting’s `Author` as a value and prematurely settle the deferred parameter question.

**Remaining concern.** The wire representation must preserve the full identity scope. Two Posting instances can share the same schema tag for Posts and both allocate counter 1. Their wire identities must remain distinct and decode to the correct instance even when held through the same `Target` parameter. If recovery uses a new allocation epoch, preserve that distinction on the wire too, while keeping existing references to restored members valid.

---

## Fable 5.2

**Accept with one change.**

**Change:** move "an identity is never a credential: knowing an identity grants nothing" from guidance (section 3) into the SSF meaning (section 1), next to "opaque". The engine design depends on it. The wire key is permanent and never rotated, so a leaked key has no remedy. That is only acceptable if the leak reveals order and counts and nothing else. As unenforced guidance, the property the key policy rests on is the easiest one to miss.

Two small wording points:

- Section 1 says "there is no way to create a member with a given identity", while section 2 allows it on restore. Say "no action or caller can".
- State the dangling case alongside "never reused": another concept may still hold a deleted member's identity, and that is safe only because the identity is never reissued.

**Remaining concern, not blocking:** what error messages print is still undecided. Brief 3's errors name members (`u2`, `u7`). If those are internal counters, every uniqueness error shown to a client leaks the order and counts the wire encoding exists to hide. Errors should print the wire form, and that should be decided with the deferred "symbolic names in tests" item.
