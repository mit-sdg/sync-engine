# Identities

Members of a set have implicit identities; a specification never writes an ID
field.

```text
concept Posting [Author]

a set of Posts with
  an Author
  a Body
```

When an action adds a post, the engine gives it a new identity, say p1. Other
concepts can hold p1: if Commenting's `Target` is bound to Posting's `Post`,
each comment refers to its post by identity. A parameter's members (`Author`)
come from outside; a value type (`Body`) is a plain value.

This part changes no SSF syntax. It is split by kind of change: what an
identity means (part of SSF), how the engine provides it, guidance for
authors, and what is deferred.

## What an identity means (SSF)

**Only an owned top-level set or sequence allocates fresh identities.** A
subset, including a singleton subset, shares each member's parent identity. A
parameter's members come from outside. Any capitalized name that is not a set,
a subset, or a parameter is a value type:

```text
a set of Messages with
  a Nonce                            ← a value: the action generates it
```

If nonces must be tracked, listed, or referred to, declare them; a set with no
fields is fine:

```text
a set of Nonces with
  an issuedAt Time

a set of Messages with
  a Nonce                            ← now a reference to a member of Nonces
```

This follows from value-type inference, and confirms the team's earlier
compromise that allocated individuals belong to a top-level set.

**Some things have no identity:** a singleton (`a Terms with …`), and a pair in
a set field's block (`a set of Recipes with a set of Ingredients with an
Amount`, where "flour in Bread" is identified by the pair). If something must
refer to one such pair, it becomes its own set.

**An identity promises:**

| Promise | Meaning |
| --- | --- |
| Opaque | no meaning and no order; p1 and p2 say nothing about which is older. Order is state (`seq`, or a field). |
| Stable | never changes during the member's life, including across stage changes; a subset member has its parent's identity |
| Distinct across sets and concept instances | if Commenting's `Target` holds both posts and photos, "post 5" and "photo 5" are different identities |
| Never reused | a deleted identity never comes back, even after restoring a backup |
| Never chosen by callers | no action or caller can create a member with a given identity |
| Never a credential | knowing an identity grants nothing; identities appear in URLs, logs, and other concepts' state |

Why "never reused" matters:

| Step | Action | State |
| --- | --- | --- |
| 1 | publish post p1 | Posts: p1 |
| 2 | comment c1 on p1 | Comments: c1 → p1 |
| 3 | delete p1 | Posts: (empty); Commenting still holds p1 as c1's target |
| 4 | publish a new post | it gets p2, **never p1** |

If p1 came back, comment c1 would silently attach to an unrelated post. Never
reusing identities is what makes a leftover identity in another concept
harmless; removing the leftover comment is a reaction's job.

And after a restore:

| Step | Event | Next identity |
| --- | --- | --- |
| 1 | backup taken | 1001 |
| 2 | post 1001 is created and its link is emailed | 1002 |
| 3 | the backup is restored | must not be 1001 again |

**Why "never a credential" is part of the meaning.** Being able to name a
document is not permission to read it. The engine's wire key is permanent, so a
leaked key has no remedy; that is acceptable only because a leak reveals order
and counts, and nothing else.

## How the engine provides it (engine design)

- **Representation:** a 64-bit counter that carries its set and concept
  instance. Compact and fast to index.
- **The counter only goes up.** Its high-water mark survives restores: it is
  recorded outside the store, or a new numbering epoch starts on restore.
  Identities skipped by rolled-back flows leave harmless gaps.
- **On the wire:** a keyed encoding, giving something like `post_7Kx9qT2`.
  - It hides creation order and counts.
  - It preserves the identity's full scope: two instances of Posting can both
    allocate post number 1, and their wire identities stay distinct and decode
    to the right instance, even when held through the same `Target`. If a
    restore starts a new numbering epoch, the epoch is preserved too, and
    existing references to restored members stay valid.
  - The set tag is a stable number recorded in the schema, so renaming `Posts`
    to `Articles` breaks no links.
  - The key is permanent data: generated once, backed up with the store, never
    rotated, because every stored link depends on it.
- **Hidden order stays hidden:** generated Rust returns sets unordered, and the
  test harness shuffles them.
- **Randomness:** `tx.random()` is secure in production and seeded in tests.
- **Secret-token type:** a standard value type in the engine's library, for
  credentials:
  - made from secure randomness;
  - stored only as a hash, so the raw token cannot be returned after the
    creating action, even by mistake;
  - never printed in errors;
  - looked up by hashing what the client presents.
- **Setting identities directly** happens only when restoring this engine's own
  data (moving between engine versions, or renaming a set). The counter then
  moves past every identity set.

## Guidance for authors (not enforced)

- **Set or value?** If something must be referable from elsewhere, or must
  never be reused, declare a set. If it only needs to be fresh, it is a value.
- **Natural keys are `unique` fields,** not identities:

  ```text
  a set of Accounts with
    a unique Username                ← find_by_username("ari")
    a PasswordHash
  ```

  Renaming Ari changes one field; every concept holding the account's identity
  is unaffected.
- **Credentials are values,** using the secret-token type. An identity is never
  a credential.

  ```text
  concept Sessioning [Subject]

  a set of Sessions with
    a Subject
    a unique Token                   ← what the client presents
    an expiresAt Time
  ```

  | Step | Action | Session s1 |
  | --- | --- | --- |
  | 1 | Ari signs in | token `9fK…` returned once; only its hash is stored |
  | 2 | a request presents `9fK…` | finds s1 ✓ |
  | 3 | refresh the session | new token `Qx2…`; still session s1 |
  | 4 | a request presents the old `9fK…` | no session ✗ |
  | 5 | sign out | s1 deleted |

  The same shape covers invitations, share links, and reset tokens.

  **Codes that must be shown again,** such as a class join code, or a share
  link the owner copies again weeks later, cannot be stored only as a hash.
  For those, the engine's library has a second type, a **displayable code**:
  stored as created, rotatable, never printed in errors, and readable only
  through an explicit query. Do not use a plain `unique` value for them, and
  do not regenerate the code each time it is viewed, which would break codes
  already handed out. Rejected alternatives: making every identity
  128 random bits (slower and larger everywhere, and identities still end up
  in logs), and a marker making a set's identities secret (new syntax, and the
  credential still cannot be rotated).
- **External identifiers are values,** scoped to their issuer where needed:

  ```text
  a set of Customers with
    an Account
    a Provider is Stripe or Paddle
    a ProviderCustomerId
    unique provider and providerCustomerId
  ```

- **Imports** give each record a fresh identity plus `an optional unique
  LegacyId`, and resolve old references through `find_by_legacy_id`.

The engine makes the safe choices easy but cannot forbid the unsafe ones: an
author can still declare `Token` as a plain string.

## Deferred

- **Creating members on the client, and retries.** A client that creates a
  post offline, or retries a request, sends a unique request key (a value).
  The server makes creation idempotent and maps the client's temporary
  reference to the real identity. Callers still never choose identities. This
  belongs with compositions and the client protocol, and **must be settled
  before the wire protocol is fixed**: for a sync engine, optimistic creation
  is a core path, and the response must carry the mapping from temporary
  reference to real identity.
- **What a parameter may be bound to:** decided 2026-12-07: a type a
  concept in the app owns, or a closed list of them with `or`; never a value
  ([../compositions/01-application-file.md](../compositions/01-application-file.md)).
- **Symbolic names for members in tests,** so tests do not depend on counter
  values, decided together with **what error messages print**. Errors shown to
  clients must print the wire form, never internal counters, which would leak
  the order and counts the encoding hides. (Examples in these notes, such as
  `u2`, are illustrative.)

## How this was decided

Brief `../advisors/06-identities/1-brief.md`: all three advisors (Opus 5.5,
GPT-6.2 Astra, Fable 5.2) accepted the four main points (sets create
identities; opaque, never reused, never chosen; credentials are values;
external identifiers are values). They added token hashing and backup safety
(all three), distinctness across sets (Astra, Fable), the permanent key and
stable set tag (Opus, Fable), "knowing an identity grants nothing" and
shuffled tests (Opus, Fable), issuer-scoped identifiers (Astra), and the
client-creation question (Opus, Fable). The lead designer asked for the split
into SSF meaning, engine design, guidance, and deferred items. The final
wording went to the advisors as `../advisors/06-identities/2-final-brief.md`. Opus 5.5 added
the displayable-code type and asked that client-side creation be settled before
the wire protocol; Fable 5.2 moved "never a credential" into the meaning and
asked that errors print the wire form; GPT-6.2 Astra made explicit that only
owned top-level sets allocate identities (subsets share them, and parameters
are resolved before a name is taken as a value type) and that the wire form
keeps the full scope.
