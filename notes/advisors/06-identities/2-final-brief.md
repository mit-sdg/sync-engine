# Advisory brief 4b: identities, final check

This is a short follow-up to brief 4, in the same conversation. Do not read any
other file, run other commands, or search. This is analysis only: do not edit,
create, or delete any files, and do not write code. Answer directly in your
reply.

The three advisors' answers to brief 4 were combined into the version below.
It is split by kind of change. Nothing changes in SSF's syntax.

## 1. SSF meaning (part of the SSF proposal; the engine enforces it)

- Only a declared set creates identities. Any other capitalized name is a
  value. Singletons, and pairs in a set field's `with` block, have no identity.
- An identity is **opaque**: no meaning, no order.
- An identity is **stable**: it never changes during the member's life,
  including across stage changes. A subset member has its parent's identity.
- An identity is **distinct across all sets and concept instances**, because
  one parameter (Commenting's `Target`) may hold identities from several sets.
- An identity is **never reused**, including after restoring a backup.
- **Callers never choose** a new member's identity. There is no way to create a
  member with a given identity.

## 2. Engine design (binding; recorded in the engine notes, not SSF)

- Internally, a 64-bit counter carrying its set and concept instance.
- The counter only goes up. Its high-water mark survives restores (recorded
  outside the store, or a new numbering epoch on restore). Gaps from
  rolled-back flows are harmless.
- On the wire: a keyed encoding that hides order and counts, with a stable
  numeric set tag recorded in the schema (renaming a set breaks no links). The
  key is permanent data: generated once, backed up with the store, never
  rotated.
- Generated Rust returns sets unordered, and the test harness shuffles them.
- `tx.random()` is secure in production and seeded in tests.
- A standard **secret-token type** in the engine's library: made from secure
  randomness; stored only as a hash, so the raw token cannot be returned after
  the creating action; never printed in errors; looked up by hashing what the
  client presents.
- Identities are set directly only when restoring this engine's own data, and
  the counter then moves past every identity set.

## 3. Guidance for authors (documentation; not enforced)

- If something must be referable from elsewhere or never reused, declare a
  set; if it only needs to be fresh, it is a value.
- Natural keys are `unique` fields (`a unique Username`), not identities.
- Credentials (sessions, invitations, share links, reset tokens) use the
  secret-token type. An identity is never a credential: knowing an identity
  grants nothing.
- External identifiers are values, scoped to their issuer where needed
  (`unique provider and providerCustomerId`).
- Imports give records fresh identities plus `an optional unique LegacyId`.

## 4. Deferred

- Request keys for idempotent creation, and client-side temporary references
  (callers still never choose identities).
- What a parameter may be bound to: only identities from owned sets, or also
  values.
- Symbolic names for members in tests.

## What to send back

One of: **accept**, **accept with a change** (say which), or **reject** (say
why). Then name any remaining concern you consider serious. Keep it under 200
words.
