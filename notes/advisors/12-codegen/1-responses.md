# The generated Rust, round 1: responses

Response to `1-brief.md`, saved verbatim.

---

## GPT-6.2 Astra

**1. Parameters and identities.** Keep `publishing::Author` as a nominal newtype. Converting `posting::PostId` to a composition’s `Target` should preserve the identity, not allocate one, copy a row, or round-trip through a wire string. Generate the conversion at the **binding**, not as a blanket `From<PostId> for Target`: two instances of the same concept have the same Rust types but can have different bindings.

A reasonable initial layout is:

```text
Id  = u64 allocation counter
Ref = (origin: u64, id: Id)     // 16 bytes, engine-private layout
```

`origin` names a durable allocation namespace: concept instance, owned set, and epoch if counters restart on restore. An owned `PostId` can wrap the same `Ref`; a local table can index by the eight-byte `Id` after checking the origin. A bare counter in `PostId` is insufficient if an action receives a post from another Posting instance. Neither type needs public ordering, numeric constructors, or raw-counter formatting.

Wire encoding is a boundary operation on the **full** reference using the permanent key. A display prefix is not scope. Old origins must remain decodable after rename or restore; new allocations must not reuse an `(origin, id)` pair. This needs durable namespace assignments, not tags derived from declaration order or spelling. That registry is not a saved copy of the checked schema. The newtype costs nothing beyond `Ref`; the scope word does cost space in reference-heavy rows. Keep layout private. Also, `08-identities.md` leaves value-bound parameters open: identity-backed parameters suffice now, but promising `Copy` or universal conversion to `Ref` for every future parameter would constrain that decision.

**2. Mapping corrections.**

- **Distinguish a classification value from a member’s stage data.** Generate a shared fieldless `Status` for signatures, wire values, and unique keys, and an owner-specific `PostStatus::{Draft, Published { published_at: Time }, Archived}` with `kind() -> Status`. Two sets can share `Status` without sharing the fields of their Published stages. A client choosing `"published"` hasn’t supplied a timestamp. There is a concrete schema gap: `a workflow Status is …` and `a previous Status` in the same block both yield `Type::Classification("Status")`. Record **which field defines the stages** in the checked schema; codegen cannot reliably reconstruct it.
- Follow `Stage.within` recursively. A nested classification lives in the enclosing variant, or in the membership row if declared on a plain subset. A nested stage sees inherited fields without duplicating them. Changing the outer stage drops its nested payload; it does **not** clear references elsewhere. `a Resolved Note` should indeed hold `NoteId`, not a durable “proof of resolution.” Validate membership in the final transaction state, including references in collection elements and pair fields.
- Give parameter identity and data different names, e.g. `users().set(user: User, fields: UserFields)`. This supplies local fields; it neither allocates nor deletes the outside user. A singleton subset needs a read of **both** parent identity and membership fields. Exactly-one forms have no `clear`; absence is observable via `try_get` during startup. An ordered subset reorders existing parent IDs; a field seq may repeat, so “remove this occurrence” must not silently mean “remove by value.”
- Use a scoped pair accessor: `recipe_ingredients(bread).set(flour, RecipeIngredientFields { … })`. No pair ID. Removing bread removes its pairs; deleting flour does not silently repair bread. `recipe_ingredients(bread).find_by_step(&step)` returns the **element**, not a recipe or invented entry. Likewise `applied_uses().find_by_learner_and_item(…)` returns a parent `UseId`. Include inherited fields in keys; compare stored forms and classification tags, and take present key components only. A mid-swap lookup can see two matches: use `Result<Option<Id>, Fault>`, not arbitrary-first `Option`. The swap itself is legal at commit.
- `add(Post) -> PostId` alone cannot construct the first row with a required self-reference, or two mutually referring rows. Allow the engine to reserve a fresh typed ID within the flow and require it to be filled before commit. That is not caller-chosen identity.

**3. Transaction interface.** Keep `Tx<State>` as a restricted view of **one flow transaction**, not a separately committing transaction per concept. Prefer a short-lived generated read view, `get(id) -> Option<PostView<'_>>`, with field accessors, explicit writes such as `set_title`, and scans yielding typed IDs. The view can initially borrow a struct; it need not promise `&Post`, `Deref<Target=Post>`, or a clone of every collection. Authors can retain IDs or selected owned values across writes. Don’t expose `&mut Post`: stage changes, unique keys, and reverse references all need observable writes. In Rust, an app cannot add inherent methods to the engine crate’s `Tx`; use a generated local facade or extension trait.

All reads must see the flow’s own writes. A snapshot plus checking written rows is **not** serializability: one flow can see no references and delete a member while another sees the member and adds a reference. Validate reads, including misses and scan predicates, and promises against concurrent commits at one atomic publication point across concepts. Coarse table versions are a sound first implementation; narrower key/range tracking can follow without changing action code. Keep retry policy and irreversible side effects outside accessors and replayable action bodies.

**4. Stability.** Stabilize SSF meanings before action signatures, iterator types, or wire DTOs. Resolve value types per concept, not exclusively through `crate::values::Title`: unrelated concepts may choose different representations for that name. Test generated Rust by **compiling** small apps, not only snapshotting text. A fixture with a shared classification, different stage payloads, and two instances of one concept will exercise the boundaries most likely to break when compositions arrive.
