# Advisor responses: where identities come from

Responses to `ssf-04-identities.md`, saved verbatim from each advisor's final reply.

---

## Opus 5.5

**1. Recommendations**

**Q1. Confirm (a): only a declared set creates identities.** The difference between an identity and a value is that the engine guarantees an identity refers to a member (promise 1). A value has no such guarantee. If nonces only need to be distinct, they are values: `a unique Nonce`. If anything should refer to them, the author writes `a set of Nonces`, which is one line with no fields, already allowed by the same form as `a set of Flagged Notes`. Option (b) would add a marker to save that one line.

**Q2. Accept all three promises.** Opaque, never reused, and never chosen by callers are right. Two additions:

- **Never reused must survive a restore from backup.** Say a backup is taken when the counter is at 1000, and before the restore, post 1001 was shared in emails. After the restore, a new post gets 1001, and the old links open it. This is exactly the case "never reused" exists to prevent. The fix is to record the counter's high-water mark outside the database, or to encode the identity with a restore epoch.
- **Opaque needs enforcement.** Code will sort by identity because it happens to work. Leave the order of iterating a set unspecified, and shuffle it in tests so any reliance on it fails.

**Q3. Choose (c): secrets are values.** It separates authentication from reference. Identities can then be logged, put in URLs, and held by other concepts freely. Tokens can be rotated or revoked without changing the session's identity. One change: **store a hash of the token, not the token.**

```text
a set of Sessions with
  a Subject
  a unique TokenHash
  an expiresAt Time
```

The action generates the token from the transaction's randomness, returns it once to the client, and stores only the hash. The generated lookup takes a hash. This fits the decision that equality uses the stored form. Otherwise, one leak of the database is a leak of every live session.

I would reject (a): it makes every identity bigger, and it treats every identity as a credential, which is wrong for the many identities that appear in logs and URLs. I would reject (b): it adds a keyword, and the credential still cannot be rotated.

**Q4. Accept: external identifiers are values.** An import does not need to set identities either. It creates members, records `a unique LegacyId` on each, and resolves old references through `find_by_legacy_id`. Limit direct setting of identities to restoring this engine's own data. Even then, the counter must be advanced past every identity that is set.

**2. Risks**

- **The server key becomes permanent.** Every external link depends on the keyed permutation. If the key is rotated or lost, all shared URLs break. Treat the key as part of the data and back it up with it.
- **The set tag must not be the set's name.** If the tag is the name, renaming `Posts` to `Articles` breaks every link. Use a stable number recorded in the state's schema.
- **The encoding is not access control.** A 64-bit permutation hides counts and order, but it must not be presented as unguessable. "Anyone with the link can view" belongs in Q3's token model, not on an encoded identity.
- **Across concepts, nothing keeps references valid.** When a post is deleted, Commenting's `Target` still holds its identity. Never-reuse makes that safe, because the identity will not attach to something new. Cleaning up is still a reaction's job, and the documentation should say so.

**3. What the brief missed**

- **Creating members on the client.** This is a sync engine, so clients will want to create a post while offline or optimistically, and refer to it before the server answers. "Never chosen by callers" rules out identities generated on the client. The brief needs an explicit answer. I suggest that a client supplies a temporary local reference, together with a unique idempotency key (a value), and the server maps the local reference to the real identity in its response. Deciding this now avoids weakening "never chosen by callers" later.
- **Exposure rules.** The brief should say which identities may appear on the wire. Token values should never be returned after the action that creates them.

---

## GPT-6.2 Astra

---

**Q1 — Choose (a).** A concept creates identities only for members of its declared, owned sets. A fieldless `set of Nonces` is enough when membership matters, for example when an action must determine whether a nonce is still outstanding. If a message only needs a nonce value, `a Nonce` already says that. A subset selects existing identities, and a parameter receives identities from outside the concept. Neither needs an allocation mechanism.

**Q2 — Accept all three promises.** An identity is opaque, has no semantic order, and is allocated by the engine. Its scope should include the owning concept instance and set, so two separately instantiated Posting concepts can each allocate their first Post without ambiguity. Generated types should preserve that distinction, and the wire decoder should validate the expected scope. Deleting a Post can leave Commenting with a stale Target. Nonreuse guarantees that the Target can never silently designate a later Post. The composition decides what should happen to the comment.

**Q3 — Choose (c).** A session identity lets other concepts refer to the session across token rotations. A bearer token proves possession and has its own expiry and revocation rules. `unique` guarantees one matching session per token, but unpredictability must come from cryptographically secure production randomness. For sessions, I would store a unique token digest and return the original token only when issuing it. On presentation, the action computes the digest, looks up the session, and checks expiry and revocation. Keep credentials out of diagnostics, including uniqueness errors. Seeded randomness belongs in the test harness.

**Q4 — Use unique value fields for external identifiers.** Scope the key to the issuer where needed. If two providers can both issue customer `123`, the provider and customer ID form the key together. Ordinary imports can preserve legacy references through a mapping from each legacy ID to its newly allocated identity. Reserve direct restoration of engine identities for migrations that must preserve existing engine references. Such a migration must preserve ownership, detect collisions, and advance the allocator beyond all previously issued identities, including deleted ones.

**One missing failure case is restoring an old backup.** Suppose a client retained Post 101, then the server restored a snapshot whose counter stopped at 100. Reissuing 101 would violate nonreuse even if the restored database passes every uniqueness check. Specify how recovery preserves the allocation high-water mark or establishes a fresh allocation namespace for new identities. Likewise, if clients persist wire identities, define how those references survive server-key rotation. The 64-bit counter and wire encoding can remain engine choices as long as recovery and rotation uphold the public promises.

---

## Fable 5.2

## 1. Recommendations

**Q1: (a), confirm.** Promise 1 ("a set holds everything of its type") only has meaning if every identity has a set, so (b) would create identities that no promise covers. The cost of (a) is one line, `a set of Nonces`, since a set with no fields is already legal. The test for authors: if something must be referable from elsewhere, or must never be reused, it is a member; if it only needs to be fresh, it is a value from the transaction handle.

**Q2: accept all three, and add two.**
- **Globally distinct.** `Target` can be bound to both `Post` and `Photo`, so Post 5 and Photo 5 must differ inside Commenting's state. The set tag therefore has to be part of the identity itself, or the counter must be global. "May be included on the wire" is not enough.
- **Stable.** An identity never changes during a member's life, including across stage changes. A subset member has its parent's identity.

**Q3: (c).** An identity names a member; a credential grants access. Identities get copied into other concepts' state, logs, URLs and the engine's own error messages, so they cannot also be secrets. Option (a) pays the cost everywhere and still leaks through those channels; (b) adds syntax and cannot rotate. Option (c) also fits the brief 3 decision: `Token` stores a hash as its stored form, and `find_by_token` hashes what the client presents.

**Q4: accept, and narrow the migration exception.** External and legacy identifiers are `an optional unique` value. Migrations should preserve identities only when moving this engine's own data (export and import, or renaming a set). A legacy import gets fresh identities plus `a unique LegacyId`.

## 2. Risks

- **Wire identities look like secrets.** `/doc/8f3a…` looks unguessable, so someone will ship it as a share link. It cannot be revoked or rotated, and it is in every log. The proposal should say plainly that knowing an identity grants nothing, and that the encoding hides counts, not access.
- **The server key is permanent data.** Rotating or losing it changes every wire identity, which breaks bookmarks, external systems' stored references and client caches. Treat it as part of the store: generated once, backed up with it, never rotated.
- **Restoring a backup rewinds the counter.** Identities issued after the backup are then reissued to different members, while clients and external systems still hold the old ones. That is exactly the silent re-attachment "never reused" exists to prevent. The counter should jump on restore, for example by an epoch.
- **Hidden order leaks anyway.** Counters make unordered iteration come out in creation order, and applications will depend on it for things like "latest posts". Generated Rust should return unordered collections, and the test harness should shuffle them.
- **Raw tokens stored.** Nothing stops an author from declaring `Token` as the raw string. Provide a standard secret-token type that hashes, so the safe choice is the easy one.
- **Retries.** With no caller-chosen identities, a retried create makes two members. The guidance should be a client-supplied `unique` request key.

## 3. What the brief missed

- **What a parameter may be bound to.** If only owned sets, then an external identifier can never be a `Target`, and wrapper sets appear. This needs deciding.
- **Dangling identities across concepts.** A deleted post's identity stays in Commenting's `Target`. That is correct, since a reaction cleans it up, but "never reused" is what makes it safe, so the two should be stated together.
- **Things without identities.** Singletons, and pairs in a set field's `with` block, should be stated to have none.
- **Identities in tests and errors.** Tests that assert `u7` make counters part of the contract. Give the harness symbolic names, and decide which form error messages print.
- **Rolled-back flows.** Identities allocated in them are skipped. Gaps are harmless because identities are opaque.
