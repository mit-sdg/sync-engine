# Review of codegen and engine, round 2: responses

Fresh reviewers, commit `b0a192a`, brief `brief.md`. Saved verbatim.

---

## GPT-6.2 Astra

Reviewed `b0a192a`. The full workspace test suite passed. I reproduced the findings below against that commit; the repository was left unchanged.

1. **Bug — Promise 4 is skipped for fieldless owned sets.** `crates/codegen/src/facts.rs:143–151` returns for row type `()` before collecting containment. **Input, ran:** `a set of Tasks`, `a set of Done Tasks`, `a Task is Done`. The checker warns but accepts this specification. A flow calling only `tx.tasks().add()` committed successfully. **Proposal:** collect containment for the declaration, not the Rust row type. Test both adding an unmarked task and removing its mark in a later flow; the latter must roll back. **Saves:** none. **Risk:** low; retain the fieldless `add()` interface.

2. **Bug — a refused flow can publish its writes in another store.** `crates/engine/src/flow.rs:78–99,263–274`. The public `Flow` owns the slots and undo log, but `Running` remembers the store separately. **Input, ran:** start with one task in A; add a second in A’s flow, open a flow on B, `std::mem::swap` the two `&mut Flow`s, commit B, then refuse A. A returned `Refused`, its state handle reported `WrongStore` on A, and the same handle read **two** tasks on B. No unsafe code or private API was involved. **Proposal:** keep transaction ownership in a store-bound guard and pass a lifetime-bound borrowed flow to callbacks, so exchanging nested flows does not compile. **Saves:** potentially 10–20 lines of slot transfer. **Risk:** medium; retain panic-rollback coverage.

3. **Bug — wrong-store identity allocation succeeds.** `crates/engine/src/identity.rs:52–56`. **Input, ran:** create an `Origin` on A, allocate twice in B’s startup, and compare the results. Startup committed `Ok(true)`: both allocations returned `Ref::INVALID`. Generated parameter `bind` accepts that reference. **Proposal:** record `WrongStore` and make public allocation return a `Result`, rather than giving callers a reusable sentinel. **Saves:** none. **Risk:** low implementation risk; callers change.

4. **Bugs — generated names capture implementation names.** Two checked concepts failed compilation with Rust 1.100:
   - `crates/codegen/src/collections.rs:383,421`: put `an edit seq of Code` under `Open Tasks`, where `Status is Open or Closed`. The generated stage pattern binds `edit`, producing `Some(edit(edit))` (**E0618**). Bind the field to a generator-owned local instead.
   - `crates/codegen/src/facts.rs:137`: `a set of Boxes (Box) with` a `Code`, plus `a set of Big Boxes`. `Box::new` resolves to the concept’s row (**E0599**). Qualify the standard type, or take a closure directly in the engine constructor.
   
   **Proposal:** add both cases to compiled fixtures, not substring tests. **Saves:** none for the immediate fixes. **Risk:** low.

5. **Bug — the printed module cannot resolve its handwritten values.** `crates/codegen/src/lib.rs:28–43`, `render.rs:65–74`. **Input, ran:** compile the printed `Sessioning.concept` module: **E0432**, no `sessioning::values`. The inline module neither declares `pub mod values;` nor imports one from outside. The build helper succeeds because it emits a *different* module shape. **Proposal:** have print and build share the same includable body; if print wraps it, declare the values module there. Compile one printed example with its real `values.rs`. **Saves:** ~10 lines of separate wrapping/indentation. **Risk:** low; snapshots change.

6. **Diagnostic bug — two distinct members print identically.** `crates/engine/src/row_ref.rs:53–62`. **Input, ran:** bind the first identity from each of two origins as `User` and assign both the same unique code. The fault ends `Users#1: Users#1`. **Proposal:** include origin information when displayed member labels collide. **Saves:** none. **Risk:** low; preserve unambiguous messages.

7. **Readability and size — stop hand-formatting generated Rust in fragments.** `Sessioning.rs.expected:53–66` spreads two ordinary constructor calls over eleven lines; `format.rs:24–64` parses signature text to decide line breaks. `state.rs`, `facts.rs`, and `collections.rs` make additional layout decisions. **Proposal:** emit complete items with simple indentation; use pinned rustfmt at the print/snapshot boundary, not inside the pure generator. Emit the fixed set, sequence and pair method families in `collections.rs:146–288` as three templates rather than building each signature, chain and body separately. Keep projection and unique-key logic in Rust. **Saves:** ~90–120 codegen lines for layout, another ~70–100 for collection methods. **Risk:** low semantic risk; review snapshot churn separately.

8. **Size — consolidate engine operations, not promise checks.** `rows.rs` and `sequence.rs` repeatedly apply a replacement, capture the old value, and register its inverse. Put that pattern on typed slots (~35–50 lines saved). Share required/optional/startup reads between `Single<T>` and `SingleSubset<T>` at the cell level (~25–40). Let table and singleton-subset accessors share member lookup through `Members` (~20–30). Accept a collector directly, using a no-op where necessary, instead of boxing an optional callback and wrapping it in another closure (`table.rs:78–98`, `single_subset.rs:30–43`; ~15–25). **Risk:** medium. Add a refusal test that alternates two moves into the same sequence gap until retagging occurs, then verifies restored order and a subsequent move. That exercises a distinct undo path; the assertion that a freshly constructed featured item still contains its literal `43` does not.

**Size estimate:** with behavior and indexed storage retained, roughly **2,350–2,425 lines for codegen** and **1,800–1,850 for engine**. I would fix the silent commits before pursuing the lower targets.

**Verdict: NOT HAPPY**

---

## Opus 5.5

# Review of b0a192a: `codegen`, `engine`, and the generated code

I found two bugs. In each, a valid concept produces generated code that doesn't compile; I built both. I found no bug in the promise checks or in rollback.

What I ran: `cargo test` passes. I also built a scratch app at `/tmp/review-opus-cg2/probe` (source only; I deleted its build output) with these probe concepts:

- **Grading:** a stage inside a stage, with `unique releasedOn` on Late Grades and a `Late Grade` reference.
- **Triaging:** a classification on a plain subset, plus a unique that uses a base field.
- **Spotlighting:** a classification on a singleton subset, set fields with pairs inside stages, and a parameter set with fields.
- **Moderating:** an optional classification with stages, `unique role`, a classification shared by two sets, and a seq subset with fields.
- **Banning:** an implicit parameter set with a singleton subset.
- **Shipping:** a required singleton subset with fields, and an optional field inside a two-field unique.

These probes passed at run time:

- Leaving a nested stage while an `Appeal` still holds it fails at commit with Promise 3.
- Uniqueness scoped to a stage, and to a subset using a base field, holds when a base field changes.
- A refused flow rolls back rows, order, and indexes.
- An identity leaked by a rolled-back flow is rejected by subsets and singleton subsets with Promise 1.
- Removing the required singleton-subset member gives Promise 2.
- Duplicates with an unset optional unique field are allowed.

## Ranked findings

**1. Bug: a member or parameter named `Box` breaks the generated code.**
- **Where:** `codegen/src/facts.rs:131` emits `Some(Box::new(move |…|))`. The reserved names at `render.rs:17` don't include `Box`.
- **Input (built):** `concept Packing [Box]` with `a set of Boxes (Box) with a Label` and `a set of Sealed Boxes`. Owned sets fail the same way, e.g. `a set of Boxes (Box) with …` gives `pub struct Box`.
- **Result:** `error[E0599]: no associated function named new found for struct Box`.
- **Proposal:** have `Table::subset` and `SingleSubset::new` take `impl Fn(…) + 'static` instead of `Option<CollectRow<T>>`. That removes `Box` from the generated code and the `CollectRow` alias from the engine. The quick fix is to reserve `Box`.
- **Saves:** about 5 lines and one type alias.
- **Risk:** low.

**2. Bug: a stage field named `edit` breaks the collection accessor.**
- **Where:** `collections.rs` `project` binds the field by its Rust name (`let DocStatus::Done { edit, .. } = &mut row.status`), then calls `Some(edit(edit))`.
- **Input (built):** `a set of Docs with a Status is Draft or Done`, then `a set of Done Docs with an edit set of Change`.
- **Result:** `E0618: expected function, found &mut engine::Set`.
- **Proposal:** bind with a fixed local (`{ edit: value, .. }`), or rename the closure parameter to something an SSF name can't produce. Also add `Box` and `edit` to the NameChecks fixture.
- **Risk:** low.

**3. Readability: unused stage bindings in the generated code.**
- **Where:** `facts.rs` `stages`. Generated examples include `Dismissed { explanation: dismissed_explanation }` and `released_released_on`, with `#[allow(unused_variables)]` on every `facts` and on `State::new`.
- **Proposal:**
  - Bind a field only when it is used; otherwise write `{ .. }`.
  - Bind by the field's own name. SSF already forbids re-declaring a field inside a nested stage, so names can't clash.
  - Drop the `Bindings::names` claiming and the `#[allow]` emission.
- **Saves:** about 25 codegen lines and 1–3 generated lines per stage.
- **Risk:** low.

**4. Less code: two output paths for one file.**
- **Where:**
  - `lib.rs::generate` wraps the output in `pub mod` with `///` comments.
  - `build.rs` writes `//` comments without the wrapper.
  - `Concept::with_purpose(marker, …)`, `rules(…, marker, …)` and the `generate` re-indent loop all exist because of the two forms.
  - `main.rs` compiles `mod errors; mod input;` a second time, so `errors::collision` needs `#[allow(dead_code)]`.
- **Proposal:** one `codegen::file(path) -> Result<String, String>` that both the build script and the print command use. The print command then shows exactly what the build writes.
- **Saves:** about 30 lines and the `marker` concept.
- **Risk:** low.

**5. Less code: the stale-output manifest.**
- **Where:** `build.rs:56-90` (`.codegen-outputs`, path-component checks, `remove_file`).
- **Problem:** apps `include!` each generated file by name, so a stale file in `OUT_DIR` is never compiled.
- **Proposal:** delete the manifest and the cleanup.
- **Saves:** about 25 lines.
- **Risk:** low.

**6. Less code: hand-written rustfmt layout.**
- **Where:**
  - `format.rs::function` (a 35-line signature splitter) and `chain`.
  - Width checks: `facts.rs::key` (`+30 <= 100`), `state.rs` (`declarations.len() <= 24`), `facts.rs` (`field.len() < 40`).
  - Every `chain(…)` call site in `access.rs` and `collections.rs`.
- **Problem:** the output still isn't rustfmt-shaped: `engine::Members::new(\n store, relations, USERS,\n)`, the `.initially(...)` indent, and `self\n.collection()`.
- **Proposal:** emit plain one-line items and format once, either with `prettyplease` inside `codegen` or by running `rustfmt` in the print command and snapshot test.
- **Saves:** about 100 lines.
- **Risk:** one dependency, or rustfmt needed in tests. Compile errors that point into `OUT_DIR` stay readable with `prettyplease`.

**7. Less code: `SingleSubset` largely duplicates `Single`.**
- **Where:** `single_subset.rs` (170 lines) against `single.rs` (122).
- **Problem:** both repeat `get`, `optional`, `try_get`, `set`, `clear`, `change` and the required-at-startup refresh. `required_fields` and `fields` mirror `get` and `optional`.
- **Proposal:** use `Single<(Ref, T)>` plus a membership source, or make the required/optional logic shared.
- **Saves:** about 60–70 lines.
- **Risk:** medium.

**8. Less code: spaced tags for top-level seq order.**
- **Where:** `sequence.rs` `Order`, `Tags`, `gap_before`, `retag` and `GAP` (about 110 lines).
- **Problem:** spaced tags only pay off with persistence, which isn't built.
- **Proposal:** in memory, use `Vec<Ref>` with position undo, as field seqs already do.
- **Saves:** about 70 lines.
- **Risk:** O(n) moves; fine for now.

**9. Readability: odd generated accessors.**
- `Tx::defaults_parts()` and the other collection factories on a required singleton start with `let _ = self.state.defaults.tx(self.flow).get();`. It looks like dead code but records a fault. Since `change` already reports `missing_member`, let the read path report it too, or drop the line.
- Collection `append(...) -> bool` is `#[must_use]` but can only return `true` unless the flow has already faulted (`change` faults on `None`). Return `()`.
- `format::method` decides `#[must_use]` from the signature text (`ends_with(" -> bool") && !starts_with("contains(")`). Make it an explicit argument.
- **Saves:** about 10 lines. **Risk:** low.

**10. Readability: string sentinels in `Model`.**
- **Where:** `model.rs`, `access.rs` and `collections.rs`. `Block` has 13 fields, and `row`, `view`, `access` and `method` use `String::new()` to mean "none". `storage()` returns `"Table"` and is compared as a string. `row_type() == "()"` is compared in about 8 places.
- **Proposal:** use `Option<String>` and a `Storage` enum, as guideline 15 asks.
- **Saves:** about 0–10 lines, but each branch becomes readable.
- **Risk:** low.

**11. Readability: `State::new` locals.**
- **Where:** generated `State::new` writes `let table_x = …; let members_of_x = table_x.members(); … Ok(Self { x: table_x, … })`.
- **Proposal:** name the locals after the fields (`let tasks = …`), use field shorthand, and call `tasks.members()` inline. This removes `state::local` and `state::members`.
- **Saves:** about 15 codegen lines and about one generated line per base set with subsets.
- **Risk:** low.

**12. Less code: the engine adds `parent_member` itself.**
- **Problem:** every generated subset closure calls `facts.parent_member(BASE, "<decl>")`, and `Table::subset` already knows both values.
- **Proposal:** add it in `install`. Most subset closures then go away (Banning-style subsets already pass `None`).
- **Saves:** about 10 lines in codegen and 1–2 generated lines per subset.
- **Risk:** low.

**13. Less code, larger change: generic collection handles.** `collections.rs` (467 lines) generates a struct with `collection()`, `change<EditResult>()` and 4–5 methods for every collection field. An engine-side `SeqTx`, `SetTx` and `PairsTx`, given read and write projection functions, would leave codegen to generate only the projections, the factory method and the pair lookups.
- **Saves:** about 130 codegen lines, against about 80 engine lines added, and about 25 generated lines per collection field.
- **Risk:** medium. The public types become generic.

**14. Tests.**
- Missing:
  - a fixture with `Box` and `edit` (finding 2);
  - a run-time test of a classification on a plain subset or a singleton subset;
  - a stage-scoped unique two levels deep (my Grading and Triaging probes).
- No redundant tests.

## Verdict: **NOT HAPPY**

The promise checks and rollback held up in every probe. Two valid concepts still fail to compile, though both fixes are small. Size is the bigger concern. Findings 3–12 take `codegen` to about **2,250** lines (about **2,100** with finding 13). Findings 7, 8 and a little dead-path trimming take `engine` to about **1,800** lines; finding 13 adds roughly 80 engine lines. Reaching 1,800 for `codegen` and 1,500 for `engine` would need a redesign, not trimming: for example, one set of facts per base set instead of `Members` with boxed sources, and `Model` keeping SSF references rather than pre-rendered strings.
