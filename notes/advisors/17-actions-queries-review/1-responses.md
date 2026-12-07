# Responses: actions and queries in spec

## Opus 5.5

**Review of `0245720` (actions and queries in `spec`)**

I exported HEAD to `/tmp/review-opus`, where `cargo test -p spec` passes. I ran every input below through `spec::read` using a scratch crate. I also ran about 70,000 one-character edits of the example concepts' action and query lines through `spec::read`. None panicked. Every case where an edit silently changed the schema was item 2. `/tmp/review-opus` has been deleted.

### 1. bug: `many(` or `optional(` with no space is "repaired" into a one-row query
- **Where:** `core/concept.pest`, the `outputs` rule (`((optional | many) ~ sp)?`), and the `LineForm::Signature` repair.
- **Problem:** The repair hint tells the author to delete the keyword. The recovered query then has shape `One`, so following the hint silently changes what the query returns.
- **Input (ran):** `find () : many(Item)` gives "Remove `many`." and `Q find One`. `latest () : optional(Item)` gives "Remove `optional`." and `Q latest One`.
- **Proposal:** Change it to `(optional | many) ~ sp?`. That matches `name ~ sp? ~ parts`, which already accepts `draft(Item)`. Alternatively, have the repair insert a space.
- **Saves:** 0 lines. **Risk:** none.

### 2. bug: an over-indented signature silently becomes prose of the previous signature
- **Where:** `core/behavior.rs`, `read`, the `next_if` condition (`line.depth > 1 || …`).
- **Problem:** A signature line indented one level too far has depth 2, so `check_depth(2)` accepts it as prose. The action or query disappears from the schema with no message. This is the only class of silent change the fuzz found (128 cases, such as `    append (List, Item)` in Listing).
- **Input (ran):**
  ```
  actions
    draft (Item)
      publish (Item)
  ```
  This reads with no diagnostics, and `publish` is missing from the schema.
- **Proposal:** In the `next_if` condition, exclude lines that fully parse as a signature (use `parse_signature`, not `starts_signature`, so prose like `Note (for reviewers): …` is unaffected). The outer loop then reports `IndentedTooFar`.
- **Saves:** 0 lines (about 2 changed). **Risk:** low. `sections.rs::actions_and_queries_use_the_same_indentation_unit_as_state` currently asserts this swallowing (`prose[0] == "run ()"`), so it needs a different prose line.

### 3. bug: misspelled `refuses` silently becomes prose
- **Where:** `grammar::behavior`, the `behavior_line` alternatives.
- **Problem:** Only the exact word `refuses` starts a refusal. An author writing a sentence naturally capitalizes it, and the refusal is lost with no message.
- **Input (ran):** `Refuses NotADraft when the item is not a draft` and `refuse Gone when gone` both become prose with no diagnostics. (`Where the item exists` is also prose, but that is legitimate English prose, so leave it.)
- **Proposal:** If the first word is within one edit of `refuses`, or equals it ignoring case, and the line parses as a `refusal_line` once that word is corrected, report `MalformedRefusal` with a "Did you mean `refuses`" hint. Requiring the parse avoids false positives such as `Refused items are archived.`
- **Saves:** about +6 lines. **Risk:** low.

### 4. bug or design: `--` cuts behavior prose and `when` text
- **Where:** `grammar::behavior`, which works on `parsed_text`.
- **Problem:** `notes/spec/02` says behavior lines are prose "like a `Rule:` line", and `01` says `--` is ordinary text in `Rule:` prose. The code instead treats `--` as a comment start, with no message.
- **Input (ran):** `The item -- now public -- is visible.` becomes the prose `The item`.
- **Proposal:** Read prose and `when` text from `line.text`, as `state_text` does for `Rule:` lines, or decide otherwise and write that down. `check_signatures.rs` currently tests the stripping (`-- a comment`).

### 5. simplify: one written `Signature` type; the checker owns the shape rules
- **Where:** `behavior.rs` lines 13–70 (`actions`, `queries`, `Entry`), `grammar::Signature`/`Outputs`, `written::Query`, and `Concept::queries: Option<…>`.
- **Problem:** The grammar builds a `Signature`, the reader splits it into an `Action` or `Query`, and the reader also applies three rules: `ActionOutputShape`, `EmptyActionOutputs` and `RefusalInQuery`. A written action also loses the shape that was written.
- **Proposal:** Use one written type, `Signature { name, inputs, outputs: Option<Outputs>, refusals, prose }`, built directly by the grammar, with `Concept { actions: Vec<Signature>, queries: Vec<Signature> }`. `behavior.rs` becomes a single `read(layout, SectionName)`. The four shape and refusal rules move into `check_signatures`'s existing Action/Query match (about +8 lines). Also drop the `Option` on `queries`: an empty `Vec` says the same thing and removes the `layout.section(...)?` and all the `.flatten()`/`.unwrap()` calls.
- **Saves:** about 35–40 lines, plus `Entry`, `written::Query` and `grammar::Signature`. **Risk:** low. `RefusalInQuery` would point at the code rather than `refuses` unless `Refusal` keeps an `at`, which moves one snapshot column.

### 6. test: signature value-type warnings are untested
- **Where:** `check/signatures.rs`, the `warn_value_type` call in `check_part`.
- **Problem:** I deleted that call in the copy and every test still passed. The warning does work: `draft (Items)` gives "`Items` is read as a value type and is also the name of a set."
- **Proposal:** Add one line, `remove (Items)`, to `concepts/bad/actions.concept`.
- **Saves:** n/a; one line adds the missing rule.

### 7. test: add failing cases for items 1–3
Add one line each to the `actions` and `queries` snapshots rather than new Rust tests.

**Tests I checked and found adequate:** deleting each of these in the copy made a test fail: the duplicate-part check, the source-order sort, refusal checks under a broken signature, and both `check_depth` calls. The snapshots cover one line per kind efficiently.

**Design note:** a constant word like `(Draft)`, which is a classification value, or a subset qualifier alone is silently accepted as a new value type in signatures. State behaves the same way, so this is consistent, but it is an easy mistake in signatures. Consider warning when a new value type equals a known classification value or qualifier.

**Verdict: NOT HAPPY.** Items 1–3 are plausible author mistakes that get no correct message, and item 5 is above the simplification bar.

## GPT-6.2 Astra

The unmodified `cargo test -p spec` passed in the clean export. I confirmed both bugs through `spec::read`, tested the proposed simplification in scratch, and deleted `/tmp/review-astra/`.

1. **Bug — a malformed header hides independent signature errors.** `crates/spec/src/core/mod.rs:17–26`, `crates/spec/src/lib.rs:38–45`. Actions and queries are parsed before `header?`, but their checker never runs if the header is unreadable. **Input (ran):**
   ```text
   concept example
   purpose
   principle
   state
   actions
     Bad ()
       refuses lowercase
   queries
     get ()
   ```
   Only `MalformedHeader` is reported. Changing `example` to `Example` reveals `SignatureNameCase`, `RefusalCodeCase`, and `QueryNeedsOutputs`; none depends on the concept name. **Proposal:** run the ordinary checker on the parsed sections even without a usable header, while continuing to return `None` for the public concept and schema. **Saves:** a second edit-and-check cycle to discover unrelated mistakes. **Risk:** missing parameters can affect type resolution; keep the provisional schema private.

2. **Bug — discarded signatures and parts register value types and can hide warnings.** `crates/spec/src/core/check/signatures.rs:45–71,79–91,116–123`. `check_part` adds a type to `schema.value_types` before either the part or its signature has been retained. **Inputs (ran, with otherwise complete sections):** `queries` containing `lookup (Ghost)` produces no checked query but leaves `["Ghost"]` in `value_types`. More consequentially, with parameter `Target`, actions `Bad (Targte)` and `assign (Targte)` produce only `SignatureNameCase`: the discarded action consumes the first-use warning, which is then suppressed on its error line. Removing `Bad` reveals `NearValueType` on `assign`. **Proposal:** keep checking rejected entries, but register and warn on first use from *retained* parts of retained signatures. **Saves:** phantom schema types and a missed typo at the surviving use. **Risk:** preserve input-before-output first-use order.

3. **Test — three signature rules can break without a red test.** `crates/spec/tests/check_signatures.rs:47–111`, `concepts/bad/actions.concept:21–27`. In scratch I discarded every checked query’s inputs; the entire `spec` suite still passed. It also passed with action `: many (Item)` and unnamed `seq of Item` accepted. **Proposal:** assert `latest.inputs` in the existing shape test. Add `pickMany () : many (Item)` and `queue (seq of Item)` to the existing negative fixture, expecting `ActionOutputShape` and `UnnamedPartCollection`. **Saves:** catches three demonstrated regressions without another test harness. **Risk:** low.

4. **Simplify — build the written action or query when its block ends.** `crates/spec/src/core/behavior.rs:13–110`, `core/mod.rs:23–24` (under `crates/spec/src/`). `read` builds a `Vec<Entry>` per section; `actions` and `queries` immediately drain it, both destructuring the same signature. **Proposal:** iterate the behavior sections in one reader and push the appropriate written object after consuming its body. Keep the existing refusal check for unreadable signatures and the distinction between absent and empty `queries`. **Saves:** my scratch version removed `Entry`, the intermediate vectors, and 20 net formatted lines including the layout iterator; all `spec` tests passed. **Risk:** low; repeated sections must remain separate block boundaries.

5. **Test — run width-independent mutations once.** `crates/spec/tests/mistakes/mutations.rs:519–538`, `crates/spec/tests/mistakes.rs:305–321`. The four-space pass repeats junk, capitalized-name, and lowercase-refusal mutations, then reruns adjacent junk pairs. The state mutations already reserve the second pass for indentation. **Proposal:** do the same for signatures; retain indentation mutations at both widths. **Saves:** across the eleven examples alone, 117 repeated single-edit reads and 43 repeated pair reads. **Risk:** low; both full-width controls and the width-sensitive cases remain.

Verdict: **NOT HAPPY**
