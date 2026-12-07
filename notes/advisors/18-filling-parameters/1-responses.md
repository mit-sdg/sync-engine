# Responses: how an application fills a concept's parameters

## GPT-6.2 Astra

**A. Allow a closed list of owned identity types. B. Require every parameter to be bound.** A binding names the origins a parameter accepts; it does not create a new identity or assert that the referenced member still exists.

```text
app Blog

concepts
  Accounting
  Posting [Author = Accounting.User]
  Commenting [Author = Accounting.User, Target = Posting.Post]
  Publishing [Item = Posting.Post]
  Flagging [Reporter = Accounting.User, Target = Posting.Post or Commenting.Comment]
```

One `Flagging` instance gives the app one moderation queue. Its existing rule compares `(reporter, target)` without knowing about posts or comments. A post and a comment with the same local number are already distinct identities. The composition checker accepts either as a target, rejects `Accounting.User`, and rejects passing a returned `Target` directly to `Publishing.archive`: not every target is a post.

For the reverse direction, narrow by origin. For example, with illustrative reaction syntax:

```text
when Flagging.uphold(flag)
where Flagging.flagDetails(flag) : (target, stage)
then case target
  Posting.Post as post          => Publishing.archive(post)
  Commenting.Comment as comment => Commenting.hide(comment)
```

The optional query must yield a row for the reaction to continue. Make `case` exhaustive unless an ignored branch is explicit. Adding a third target then points the author to the routing decision that needs revisiting.

**Generated Rust:** keep `flagging::Target` as the 16-byte wrapper in concept code and indexes. Generate the following in the *app adapter*, not in the reusable concept (signatures abbreviated):

```rust
enum FlagTarget { Post(PostingPostId), Comment(CommentingCommentId) }
fn bind_post(id: PostingPostId) -> flagging::Target;
fn bind_comment(id: CommentingCommentId) -> flagging::Target;
fn classify(t: flagging::Target, origins: &BlogOrigins) -> Result<FlagTarget, Fault>;
```

The enum is a temporary view for dispatch, not a second tag stored on every row. The adapter’s ID types must distinguish **instances**, including aliases of the same concept. Check untrusted IDs against the actual store and allowed instance/set origins at ingress; don’t expose an unchecked raw-ID conversion to requests. An unexpected stored origin is a fault, not a branch to skip.

Separate instances remain right for *independent* queues or policies. A shared `Resource` concept is right when resources have behavior or a lifecycle of their own; otherwise it adds a second identity per target, registration, reverse lookup, and deletion rules merely to express “post or comment.”

**Why not leave a parameter open?**

- **Any app identity** keeps the representation, equality, and indexing cheap, but passing a post as a session subject now type-checks. Reverse routing and clients must accommodate every origin, including ones added later. That is not the same contract as a closed list.
- **Any outside identifier** changes the data model. An issuer-scoped sign-in string needs defined equality, indexing, persistence, and wire encoding; it cannot simply occupy an identity slot. Let an owning concept map `(issuer, outside ID)` to a `User`. Likewise, don’t smuggle the constant `"forum"` into an identity union: bind a forum identity if the forum is an entity.
- **Rust-supplied identity** preserves the storage format but leaves the build unable to establish who issues it, which reactions can consume it, or what requests may submit. Keep raw binding in test fixtures, not as application semantics.

On the wire, use a stable instance/set discriminator plus opaque ID for multi-kind references; validate both, then check membership and authorization separately where required. Persist the mapping from durable instance/set keys to origins: reordering declarations must not reinterpret data. Removing a union arm requires checking or migrating existing references; adding one affects exhaustive reactions **and clients**, even though the stored identity layout does not change.

## Opus 5.5

**Recommendation:** for A, allow a closed list of types, and keep separate instances (option 1) for when the app really wants two queues. For B, don't allow unbound parameters in the app file. The list covers the real need behind B without the costs below.

## A: one parameter, several kinds of thing

Identities already record which concept instance and which set created them. So a union of types needs no extra tag at run time: the identity itself says whether it's a post or a comment.

**Application file**

```text
app Blog

concepts
  Accounting
  Posting [Author = Accounting.User]
  Commenting [Author = Accounting.User, Target = Posting.Post]
  Publishing [Item = Posting.Post]
  Flagging [Reporter = Accounting.User, Target = Posting.Post or Commenting.Comment]
```

**Reaction.** A type written on an output binding filters: the reaction runs only when the value is of that type. There's one reaction per kind:

```text
when Flagging.uphold (flag)
where Flagging.flagDetails (flag) : (target: Posting.Post)
then Publishing.archive (target)

when Flagging.uphold (flag)
where Flagging.flagDetails (flag) : (target: Commenting.Comment)
then Commenting.hide (target)
```

**Generated Rust.** Flagging's own code is unchanged: `Target` stays opaque, and the concept never learns there's a list. The narrowing lives in the generated app code:

```rust
// concept code (unchanged)
pub struct Target(engine::Ref);

// generated app code
pub enum FlaggingTarget { Post(posting::PostId), Comment(commenting::CommentId) }
impl FlaggingTarget {
    pub fn into_target(self) -> flagging::Target;                 // widening, always works
    pub fn of(t: flagging::Target) -> Option<FlaggingTarget>;     // reads the identity's origin
}
```

`of` returns `None` only for an identity outside the list, which is a fault.

- **Rust detail.** If concepts ever become separate crates, Rust's orphan rule forbids `From` impls between two concept crates' types in the app crate, so generate plain functions rather than `From`. The wrapper constructors from a raw identity must be visible to generated app code but not to concept code.
- **What the checker catches.** Passing `Accounting.User` as a `Target` is rejected, because `User` isn't in the list. It checks each reaction branch against its narrowed type. It can warn when a list member has no branch for an output that reactions narrow ("upheld flags on comments are never handled").
- **What clients see.** A tagged union, `{"Commenting.Comment": "…"}`, so the UI knows what to render.

**Why not the other options**
- **Option 3 (leave it open)** loses the user-versus-target check.
- **Option 4 (a shared concept)** creates a concept with no behavior of its own, and every create in Posting and Commenting then needs a registration reaction. That's glue posing as a concept, and it adds a flow step where things can go wrong.

## B: a parameter left unbound

- **Meaning 1, any identity.** This is an open union that grows silently as concepts are added. The checker can no longer catch a user passed as a post, and reactions can't be exhaustive. Anyone who wants this can write the list.
- **Meaning 2, any identifier including outside values.** This breaks the decision that outside identifiers are values:
  - Storage and indexes would need a parameter of unknown representation.
  - Equality between an outside ID and an identity is undefined.
  - Two sign-in providers could produce the same string.
  - The wire would need a type tag on every parameter.
- **Meaning 3, the app's Rust supplies it.** This conflicts with "identities are never chosen by a caller": anyone holding a `Ref` can call `bind`. Keep `bind` for tests and the app boundary only.

The motivating case, sessions for outside users with no user-owning concept, is better served by a tiny stock concept. For example, `Identifying` owns `User`s, each with a unique outside ID, and has `identify (OutsideId) : (User)`. That's today's decided alternative, made cheap. If the lead designer still wants a short form, spell it out explicitly, e.g. `Sessioning [Subject = outside]`, and generate exactly that kind of mapping under it, rather than leaving it blank.

## Risks for later pieces

- **Persistence.**
  - Origins are assigned by a counter today. Stored identities need origins tied to instance and set names (e.g. `Topics.Categories`), so they survive reordering the app file, renaming with `as`, and restarts.
  - Removing a kind from a list leaves stored `Target`s of that kind. Loading must check them against the current list and refuse or migrate.
- **Requests.**
  - A client can send any identity string. Decoding has to check the origin against the list: client input is where a misuse becomes a refusal or a 400, not a fault.
  - Whether a requested post is actually a member of `Posts` is a separate check.
- **Reactions.**
  - Narrowing filters silently, so a kind with no branch is ignored. Make the "no branch" warning the default.
  - Two reactions on the same `when` that both match is fine as long as their order follows declaration order.
- **Dangling targets.** Deleting a post leaves Flagging pointing at it. That's true with or without a list, but a list makes it twice as likely. Cleanup on delete needs one reaction per kind.
- **Wire protocol.** Tag every identity with its origin (or at least every union-typed one), and keep the origin's display name stable, since clients will key caches on it.
- **Generics.** A query returning `Target`s across both kinds (`open ()`) needs the client-side union too. Generate it from the same list so there's one source of truth.

## Gemini 4 Neon

### Recommendation (A and B together)

**Bind every parameter to a closed set of owned identity types: one type (`A.X`) or a union (`A.X or B.Y`). Disallow unbound parameters.**

This solves A and B with one rule and exploits what you already built: because every identity is a 16-byte `(origin, number)` tagged with its creating concept instance and set, a closed union costs **zero** extra storage, **zero** changes to concept code, and preserves full static checking across the app.

- **For A (choose option 2: closed `or` union):**
  - Separate instances (A1) break shared queues and cross-type uniqueness rules; a registry concept (A4) adds sync boilerplate, indirection, and orphan-cleanup bugs.
  - With `Target = Posting.Post or Commenting.Comment`, the checker rejects `Accounting.User` at compile time, `Flagging` stays monomorphic (still storing 16-byte `flagging::Target`), and reactions dispatch back by narrowing on the identity's `origin` tag.
  - For cases like "a conversation or the constant `forum`", model `Forum` as a concept's singleton/root identity (`Conversing.Conversation or Forum.Site`) rather than mixing values into identity parameters.

- **For B (reject unbound parameters):**
  - *Any identity* (B1) disables static checking (`Sessioning.start(post)` compiles) and makes reverse dispatch open-ended; real apps need 2–3 known kinds, which `or` already covers.
  - *Outside identifiers* (B2) breaks your core boundary: identities are uniform 16-byte opaque keys, while external IDs are arbitrary values that can collide, change, or carry PII. If a concept genuinely operates on an external ID, pass it as a **value**; if it needs an identity, mint it in a tiny `Accounting`/`ExternalUsers` concept that maps external ID → `User`.
  - *App-supplied outside identities* (B3) violate "only owned sets create identities" and leave ownership, origin minting, and commit promises undefined. Keep `Subject::bind(...)` strictly as a unit-test helper, not an app feature.

---

### Application file, reaction, and generated Rust

**Application file:**
```text
app Blog

concepts
  Accounting
  Posting [Author = Accounting.User]
  Commenting [Author = Accounting.User, Target = Posting.Post]
  Publishing [Item = Posting.Post]
  Flagging [Reporter = Accounting.User, Target = Posting.Post or Commenting.Comment]
```

**Reaction (with a sibling reaction for `Commenting.Comment`):**
```text
when Flagging.uphold (flag)
where Flagging.flagDetails (flag) : (target)
  and target is Posting.Post
then Publishing.archive (target)
```
The checker verifies `Posting.Post` is a member of `Flagging.Target` (rejecting `target is Accounting.User` as a compile error) and narrows `target` to `Posting.Post` in `then`.

**Generated Rust (app layer; `flagging::Target` itself is unchanged):**
```rust
pub enum FlagTarget {
    Post(posting::PostId),
    Comment(commenting::CommentId),
}

impl From<posting::PostId> for flagging::Target { /* wrap raw Identity */ }
impl From<commenting::CommentId> for flagging::Target { /* wrap raw Identity */ }

impl TryFrom<flagging::Target> for FlagTarget {
    type Error = Fault;
    fn try_from(t: flagging::Target) -> Result<Self, Fault> {
        match t.origin() {
            ORIGIN_POSTING_POST => Ok(Self::Post(posting::PostId::from_raw(t.raw()))),
            ORIGIN_COMMENTING_COMMENT => Ok(Self::Comment(commenting::CommentId::from_raw(t.raw()))),
            _ => Err(Fault::UnexpectedOrigin),
        }
    }
}
```
Compiled reaction:
```rust
if let Some((target, _)) = flagging.flag_details(&read_tx, flag) {
    if let FlagTarget::Post(post) = FlagTarget::try_from(target)? {
        let _ = publishing.archive(&mut tx, post);
    }
}
```

---

### Risks for later pieces

- **Reactions:** Splitting dispatch across separate `target is ...` reactions means adding a third target later (e.g., `or Profile.Bio`) can silently go unhandled. Consider an exhaustiveness warning or a grouped `match` form in `.sync` once syntax is designed.
- **Requests:** Every request taking a bound parameter must validate the incoming identity's `origin` at the boundary—rejecting a `User` ID sent to `Flagging.flag` as a client error before any concept runs.
- **Wire protocol:** Clients reading a shared moderation queue need to know whether a `Target` is a post or a comment to render it or fetch details. Encode union identities on the wire as a tagged shape derived from `origin` (e.g., `{ "kind": "Posting.Post", "id": "..." }`), rather than opaque bytes that force clients to guess.
- **Persistence:** Persisted `origin` tags couple stored rows to concept instance names and past union members. Removing a type from `or` or renaming an instance can leave old origins on disk; `TryFrom` must fault cleanly (never panic), and migrations will need explicit origin remapping or pruning.
