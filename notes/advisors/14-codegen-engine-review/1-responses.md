# Review of codegen and engine, round 1: responses

Fresh reviewers, commit `e5707fc`, brief `brief.md`. Saved verbatim.

---

## GPT-6.2 Astra

Reviewed `e5707fc`. The workspace test suite passed. I also generated, compiled, and ran additional concepts in scratch; the repository is unchanged.

1. **Rollback and uniqueness bug — `codegen/src/access.rs:74–99`, `engine/src/keys.rs`.** A read view can mutate committed state without a setter, undo entry, or index update. **Input, ran:** `Tasks` has `a unique Tag`; its Rust representation wraps `Cell<u32>`, derives `Clone + Eq + Debug`, and hashes the contained number. Insert tag 7, call `get(id).tag().0.set(8)`, then refuse the flow. The next flow reads 8, but `find_by_tag(7)` still returns the task. This does not require `Rc`, unsafe code, or an unlawful `Eq`/`Hash` implementation. **Proposal:** define the stored-value contract explicitly: no mutation through shared references or retained aliases. If rollback is to be guaranteed rather than assumed, restrict stored representations to immutable snapshots; `Clone` is not that guarantee. Keep this as a regression case. **Saves:** none. **Risk:** high; a fix affects which handwritten types are supported.

2. **Wrong compound key — `codegen/src/facts.rs:343–384`.** Nested stage bindings can silently shadow each other. **Input, ran:** `Tasks` has `Status is Done or Todo`; `Done Tasks` has `laterCode Code` and `Phase is DoneLater or Closed`; `DoneLater Tasks` has `Code` and `unique laterCode and code`. Both pattern bindings become `done_later_code`. The generated index stores `(code, code)`: lookup of `(1,7)` misses, and adding `(2,7)` alongside `(1,7)` wrongly fails commit. **Proposal:** allocate pattern names against all enclosing bindings, and test the lookup and commit, not just generated text. **Saves:** none. **Risk:** low; only generated locals need change.

3. **Identity boundary bug — `codegen/src/render.rs:60–72,139–150`.** The private `engine::Ref` field is private to the *handwritten concept’s module*, not to the generated implementation. **Input, compiled:** for `[User]` and owned `Posts`, handwritten `fn invent(p: PostId) -> User { User(p.0) }` compiles. No composition binding is needed. **Proposal:** define identity wrappers inside the private accessor module and re-export the types, not their constructors. Add a compile-fail test from the handwritten module; give composition glue its own conversion path when designed. **Saves:** none. **Risk:** medium; existing fixtures construct parameters directly.

4. **Valid concepts fail compilation — `codegen/src/model.rs:82`, `collections.rs:319`, `facts.rs:51–57`.** Three independently reproduced name captures:
   - `a set of Option (Item) with an optional Code` emits an `Option` accessor that shadows the standard type.
   - `[Output]` and `Users` with `a set of Outputs` bind `change<Output>` to the method generic instead of the parameter identity.
   - `a set of Flow (Item)` with `Code`, and `Done Flow` with `unique code`, emits `flow.get(flow, id)` on the closure argument rather than the table.

   **Proposal:** qualify standard types and separate generator-private bindings from concept names in each lexical scope. Compile these fixtures: the substring assertions in `tests/mapping.rs` cannot catch resolution errors. **Saves:** removes the special `Model::option` decision. **Risk:** low.

5. **Missing required-singleton fault — `codegen/src/collections.rs:259–288`.** Projected reads bypass the required `get` and turn a missing owner into an empty collection. **Input, ran:** plain `Settings` has required `Code` and `a set of Times`. During startup, `tx.settings_times().iter().count()` returns zero before initialization; then `set(Settings { … })` lets startup commit. A direct `settings().get()` at the same point faults, as required by `notes/ssf/06-singletons.md`. **Proposal:** check required presence when opening the projection; keep absent optional owners distinct. Cover required singleton-subset `fields()` as well. **Saves:** none. **Risk:** low.

6. **Build compatibility bug — `engine/src/identity.rs:15`.** The README requires Rust 1.88; `AtomicU64::try_update` requires 1.95. **Input:** verified with Clippy’s incompatible-MSRV check set to 1.88, not a 1.88 compiler run. **Proposal:** use the older `fetch_update` operation and run a minimum-version build in CI. **Saves:** neutral. **Risk:** low.

7. **Generated readability / less code — `Sessioning.rs.expected:69–104`, `codegen/src/access.rs:74–99,213–219`.** Keep the named read views and field getters; those read like concept code. The repeated `.map(|row| SessionView { row })` is constructor plumbing. Generate private tuple-backed views and `.map(SessionView)`, with fieldless views handled once. This removes `view_init` and its interpolation across table, singleton, and pair accessors. Separately, resolve stage parent/variant links once in `Model` instead of rediscovering them in `classifications.rs`, `model::variant`, `render.rs`, and `facts.rs`. **Saves:** roughly 15–25 generator lines for views and 45–75 for stage resolution. **Risk:** low for views; medium for nested stages.

8. **Less engine code — `engine/src/sequence.rs:10–68`.** Field sequences expose positional edits, yet `move_before` walks a tree twice to translate positions into tags. The enclosing row is already cloned on edit. Use `Vec<T>` for field sequences, preserving repeats and pre-move indices; retain spaced tags for identity-keyed top-level sequences. **Saves:** roughly 25–35 lines and one retagging path. **Risk:** low; test moves in both directions, same-position moves, and refusal after a move.

**Size estimate:** about 2,400–2,450 lines for `codegen` and 1,850–1,880 for `engine`, excluding tests. I would fix the transaction and key semantics before pursuing deeper reductions.

**Verdict: NOT HAPPY**

---

## Opus 5.5

# Review of `codegen`, `engine` and the generated code at e5707fc

`cargo test` passes on the commit. I also built a scratch crate with six new concepts that go beyond the examples:

- stages inside stages that carry pair sets with `unique` and a `seq` of a parameter;
- a parameter `seq` with fields, a unique key and stages;
- an exactly-one singleton subset with pairs, plus containment onto a stage;
- an optional classification that defines stages, with a key mixing a base field and a stage field;
- a key across two stage levels;
- names that collide with generated code (`State`, `Store`, `Relations`, `flow`, `id`, `row`, `value`, `facts`, `owner`, `tx`).

All six generate code that compiles with no warnings, and the generated facts are correct. Runtime checks I ran: a refused flow undoes seq order and the unique index; a mid-flow duplicate lookup on a pair faults; Promises 1, 3, 4 and 5 fault for keyed sets, stage keys, pair keys and containment onto a stage.

## Ranked findings

**1. Bug: writes to a collection silently do nothing.**
- **Where:** `codegen/src/collections.rs:158-211`, which emits `self.change(..).unwrap_or(false)` / `.is_some()`.
- **Problem:** if the owner is missing, or is not in the stage that holds the field, the write does nothing and the flow commits. Field setters fault with `MissingMember` in the same situation. The returned `bool` also means different things: for `add` it means "newly inserted", for pairs `set` it means "owner existed". So the caller can't tell "already there" from "nowhere to put it", and nothing is `#[must_use]`.
- **Input (I ran it):** a `Deep` order is moved to `Open`, then `tx.won_order_awards(o).set(Award(9), …)` runs: `Ok`, committed, award dropped. `tx.order_lines(removed).set(..)` also returns `Ok(false)`. `tx.orders().set_status(removed, ..)` faults.
- **Proposal:** when `change` returns `None`, record `MissingMember`, the same as `TableTx::update`. Each `bool` then has one meaning.
- **Saves:** about 0 lines. **Risk:** low.

**2. Bug: `remove` behaves differently for owned and parameter sets.**
- **Where:** `engine/src/table.rs:217`, `if self.table.origin.is_some() { remove_subsets }`. Having an origin is used as a stand-in for "this is the base set".
- **Problem:** removing a member of an owned set quietly removes its subset rows and clears a singleton subset. Removing a member of a parameter set with fields faults instead.
- **Input (I ran it):** in `Params`, `users().remove(u)` while `u` is in `Banned Users` gives a `SetMember` "Banned Users" fault. In `Single`, `items().remove(top)` gives a `SetMember` "Top Item" fault. The same calls on owned sets succeed.
- **Proposal:** decide which way it should work. `12-promises.md` says "no automatic cleanup", which suggests faulting in both cases. Then test it for both kinds of set.
- **Saves:** about 15 lines if the cascade goes (`Source.remove`, `remove_subsets`, the `register` argument). **Risk:** low.

**3. Bug (minor nondeterminism): fault text includes process-global numbers.**
- **Where:** `identity.rs:13` (the global `AtomicU64`) and `row_ref.rs` (`Display` prints `Ref {:?}`).
- **Problem:** a fault reads like `Containment is broken (a Featured Item is Live): Ref { origin: 13, number: 2 }: Ref { origin: 13, number: 2 }`. The origin depends on how many stores were created earlier in the process, so the text changes with test order, which breaks guideline 16. Containment also lists the same member twice. It is far from the messages promised in `12-promises.md`.
- **Proposal:** print as `Sets#n`, using the key and number, and drop the duplicate member.
- **Risk:** low.

**4. Readability: the generated code.** Ranked by how much it hurts:
- 130 of 1,179 lines in the snapshots are longer than 100 characters; the longest are about 250, such as `find_upheld_by_owner_and_penalty`. Code written by hand would be rustfmt-shaped. Emit multi-line bodies for anything over about 100 characters.
- There are three naming schemes for the accessor types: `Sessions`, `LimitsAccess` and `OrderLinesCollection`. Pick one, for example `SessionsTx`, `LimitsTx`, `OrderLinesTx`.
- Several generated items are noise:
  - an empty `pub struct ItemFields {\n}` for a parameter set with no fields;
  - `fn collect_hidden_items(_row: &(), _facts: …) {}`;
  - closures like `|row, _, _, facts| collect_x(row, facts)`;
  - `let _members_of_users = …`, which has a leading underscore but is used.
- `Tx::now() -> u64` exposes a raw number where the concept means a `Time`.
- On a parameter `seq`, `append(id, row)` and `set(id, row)` do exactly the same thing.
- In nested stage projections, a variable named `collection` actually holds the outcome: `let OrderStatus::Closed { outcome: collection, .. }`.

**5. Readability and fragility: codegen decides on unused names by searching its own text.**
- **Where:** `facts.rs:127` (`body.contains("row.")`), `facts.rs:201` (`each.contains("pair.")`), `facts.rs:376` (splits the arm text to find which pattern variables it uses), plus the `_row`, `_facts`, `_element` and `_state` switches.
- **Problem:** this is string matching on generated text. It can only produce warnings, never errors, but it is hard to follow.
- **Proposal:** put `#[allow(unused_variables)]` on the generated collectors, or always bind with `{ field, .. }`, and delete the heuristics.
- **Saves:** about 30 lines.

**6. Less code (codegen): give each block a kind, computed once.**
- **Where:** `model.rs`.
- **Problem:** `Location` plus about ten predicates (`stored`, `implicit`, `exactly`, `singleton_subset`, `seq`, `variant`, `scope`, `base`, `sub_blocks`) are re-derived from schema indexes at every call site. That leads to conditions like `render.rs:84`, which chains three `matches!`/`stored` tests.
- **Proposal:** compute `Block.kind: OwnedSet | ParameterSet | ImplicitSet | Singleton{exactly} | Subset{seq} | SingletonSubset{exactly} | Stage{owner, field, variant} | Pair{owner, field}` once, and replace the predicates with `match`.
- **Saves:** about 120–150 lines across `model.rs`, `render.rs`, `state.rs` and `access.rs`. **Risk:** medium, but the snapshots guard it.

**7. Less code (engine): pair positions.**
- **Where:** `set.rs` (`Pairs` keeps both a `HashMap<K, usize>` and a `BTreeMap<usize, (K, V)>`, with a renumbering branch for `usize::MAX`), `RowRef.pairs` storing `(Key, usize, String)` with a Debug-formatted string on every refresh, and `locate`, `element`, `indexed`, `find_pair`, `position`.
- **Problem:** all of that exists so a unique lookup can map an index hit back to an element. It also formats every element of a pair set each time any field of the row changes.
- **Proposal:** use a `Vec<(K, V)>` (or a key-to-element map) and have the pair `RowRef` carry the element's `KeyPart`. `find_pair` then returns the element directly, and the generated pair `find_by_*` drops `project` and `element(position)`.
- **Saves:** about 50 lines in engine and about 10 per generated lookup. **Risk:** low to medium.

**8. Less code (engine): store checks the generated API never reaches.**
- **Where:** `WrongStore` faults in `rows.rs` (twice), `sequence.rs` (twice), `relations.rs`, `identity.rs`, plus the namespace check on every `Slot`.
- **Problem:** `State::tx` already checks the store, and every slot of a state comes from one store, so these inner checks can't fire through generated code.
- **Proposal:** check once in `tx`, and make the inner accessors return early without building a fault.
- **Saves:** about 25 lines.

**9. Less code (codegen): stale-output manifest.**
- **Where:** `build.rs:46-82` (`.codegen-outputs`) and its test.
- **Problem:** a stale `.rs` file in `OUT_DIR` does no harm, because nothing `include!`s it.
- **Proposal:** delete the manifest and its test.
- **Saves:** about 35 lines plus the test. **Risk:** none.

**10. Cost note (not a bug).**
- **Where:** `TableTx::change`.
- **Problem:** every edit to a collection clones the whole row, stores the old row for undo, and recomputes every fact for that member, including every pair. Building a 1,000-element `seq` field is O(n²).
- **Proposal:** fine for milestone 1. Record it in `05-store.md` so nobody relies on it later.

**11. Tests.**

Missing failing cases:
- Containment entered from the subject side. Today it is tested only by leaving the target; joining the subject while not in the target is untested. Vouching's `trust` of an unverified user would cover it.
- Promise 1 for a parameter set with fields, the headline example in the promises note ("vouch for Bo with no Reputation"). It works in my scratch crate but is not in the repo.
- Removing a parameter-set member that is still in a subset (finding 2).
- A collection write outside its stage (finding 1).
- A panic inside an action, followed by reusing the store: the rollback happens in `Running::drop`, but nothing tests it.

Redundant: the `Publishing` principle test and `published_rows_carry_their_stage_fields` overlap a lot. Keeping one would save about 40 lines.

**Verdict: NOT HAPPY.** Findings 1 and 2 are real correctness gaps on valid concepts, both small to fix. Everything else is about readability and size. My estimate is that `codegen` could be about 1,700–1,900 lines (findings 5, 6 and 9, plus simpler collection plumbing) and `engine` about 1,450–1,550 (findings 2, 7 and 8), with no loss of behavior.

The scratch crate is in `/tmp/review-opus-cg/` and its build output has been deleted. The repository is unchanged.
