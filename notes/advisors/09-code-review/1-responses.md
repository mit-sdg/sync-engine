# Code review, round 1: responses

Responses to `1-brief.md` (commit `deb0d5e`), saved verbatim.

---

## Opus 5.5

# Review of the `spec` crate at `deb0d5e`

I read all of `src/`, the test helpers, and samples of every test file. `cargo` is not installed on this VM, so I could not run the tests. The bugs below come from tracing the code by hand. Each comes with an input to confirm it.

## Ranked findings

**1. Bug: an explicit singular on a two-word collection field drops the qualifier**
- **Where:** `check/types.rs:324-325`
- **Problem:** When a collection field has no written name but has a singular, the code resolves only the singular and ignores the type words. The field gets the wrong type and no message is given:
  ```text
  a set of People (Person)
  a set of Verified People
  a set of Teams with
    a set of Verified People (Person)    ← element is Member{People}, not SubsetMember Verified
  ```
- **Proposal:** Use the singular in place of the *last* word only: `prefix.chain([singular])`. This is the same path as the final-`s` case on lines 333-337, so the two branches merge.
- **Lines saved:** about 5.
- **Risk:** none.

**2. Bug: modifiers in any order, or repeated, are accepted**
- **Where:** `concept.pest:173` and `:180`, `(modifier ~ sp)*`
- **Problem:** `notes/ssf/07-uniqueness.md:53` gives modifiers one fixed order, but the grammar accepts `a unique optional Email` and `an optional optional Email`.
- **Proposal:** Change both rules to `(optional ~ sp)? ~ (unique ~ sp)?`. Rewriting `modifier` this way also deletes `modifiers()` (item 11).
- **Risk:** files that use the other order stop parsing. That is the intent, and a hint could point to the fixed order.

**3. Bug: wrapped classifications lose lines and get wrong positions**
- **Where:** `state.rs:301-317`
- **Problem:** Only the direct children are joined, so a grandchild is dropped without any message:
  ```text
  a Status is
    Draft or Published
      Archived            ← dropped; the classification has two values
  ```
  Also, every `Name.at` on a continuation line gets the first line's number and a column past its end, because the columns are counted on the joined text. `Name.at` is part of the public `written` output.
- **Proposal:** Report `unexpected_indent` for any grandchild. Keep a per-piece offset table so positions map back to the right line, or set `at` from `child.line` for names found in a continuation.
- **Risk:** low.

**4. Bug (confirm the intent): `--` is stripped anywhere, including in prose and `Rule:` text**
- **Where:** `lines.rs:206-211`
- **Problem:** `purpose` lines like `Lets authors share drafts -- privately` and `Rule: a score is 0--100` are cut off without any message. People often type `--` in place of a dash in prose.
- **Proposal:** Treat `--` as a comment only at the start of the text or after a space. Or do not strip it inside the purpose and principle sections and after `Rule:`.
- **Risk:** this changes what counts as a comment, so `01-parsing.md` needs updating.

**5. Bug: classification type names are never checked for collisions**
- **Where:** `check/classifications.rs:253-269`, `check/types.rs:248-253`
- **Problem:** A classification type can share a name with a set's member type, a singleton, or a parameter, and nothing reports it:
  ```text
  a set of Orders with
    a Priority is Low or High
  a set of Priorities (Priority)
  a set of Tickets with
    a Priority          ← silently Member{Priorities}
  ```
  Because of the lookup order in `one_word`, the member type wins.
- **Proposal:** When a classification type is first registered, check it against `sets[].member`, the singletons, and the parameters, the same way `singleton_name_collision` does. This is also a gap in `02-checking.md`, which should list the rule.
- **Risk:** low.

**6. Bug: a field can be declared twice on stages of a stage classification**
- **Where:** `check/fields.rs:23-27`
- **Problem:** A stage of a stage classification inherits only the top-level set's fields, although every member of that stage also has the declaring subset's fields:
  ```text
  a set of Released Grades with
    a releasedAt Time
    a Timeliness is Late or Punctual
  a set of Late Grades with
    a releasedAt Time     ← accepted; every late grade now has two `releasedAt`
  ```
  The same gap makes `unique releasedAt` on `Late Grades` an error.
- **Proposal:** When a stage comes from a classification declared on a subset, the inherited scope should also include that subset's fields. This is a design decision, so raise it before coding.

**7. Structure: one pass per block for fields, `unique` lines, and warnings**
- **Where:** `check/rules.rs:231-334`, `check/warnings.rs:33-111`, `check/fields.rs:13-60`
- **Problem:** Each block is walked about five times: classifications, fields, rules, warnings, and `Rule:` collection in `mod.rs`. Field names are recomputed in four places (`fields::name`). The block's schema slot is found three different ways: a `BTreeMap<Position, usize>` in fields and warnings, a lookup by `(set, qualifier)` in rules, and `Scope` indexes. Two pieces of bookkeeping exist only to re-match fields to the lines they came from:
  - `rules.rs:293-309`, the `next` cursor that keeps `unique` lines in source order;
  - `warnings.rs:76-83`, the `peekable` matching.

  On top of that, `rules.rs:319-333` searches for each nested set field again by name.
- **Proposal:** Do all of this in `fields::check_block`, which already has the written line and the resolved type side by side:
  1. resolve each field and run the keyword-like and value-type warnings on it right there;
  2. collect the `unique` lines while walking;
  3. after the loop, resolve those lines against `fields` and `inherited`, and push uniques in source order.

  The accidental-subset warning moves to the point where the subset's parent is resolved. Every rule it uses (sets, classification types, sets without a singular) is known by step 3.
- **Lines saved:** about 180. `rules.rs` keeps only containment (about 110 lines), and `warnings.rs` shrinks to three small functions.
- **Risk:** diagnostics come out in a different order before the final sort. Since `sort_by_key` is stable and positions differ, the `.expected` files should not change. Check that with `UPDATE_EXPECTED`.

**8. Simplify: resolve each block's slot once**
- **Where:** `check/names.rs:350-360`, `check/subsets.rs:77-138`, `fields.rs:22`, `warnings.rs:54`, `rules.rs:251-255`
- **Problem:** The subset index is handed around as a map keyed by `Position`. That works only because each declaration happens to be on its own line.
- **Proposal:** After `subsets::check`, rewrite each `Block.scope` to `Target::{Set(i), Singleton(i), Subset(i)}`, where `Subset(i)` is the index into `schema.subsets`. This deletes the map, the `(set, qualifier)` searches, and `set_members()`'s repeated linear scan, which can be stored on the block instead.
- **Lines saved:** about 30.
- **Risk:** low.

**9. Simplify: one policy for not repeating errors**
- **Where:** `names.rs:365` (`rejected_sets`), `classifications.rs:161-162` and `:295-306` (`rejected_fields` keyed by `Position`, `rejected_stages`, `reject()`), `Scope::DuplicateSubset`, `rules.rs:288-292` (`written`)
- **Problem:** There are four separate mechanisms that all prevent a second error after a first one.
- **Proposal:** Use the rule "record what was written; report once":
  - A classification that broke a rule (a repeated value, different values, a shared stage value) still adds its non-colliding stages, and its field still gets `Type::Classification`. Later references resolve, so `rejected_fields`, `rejected_stages`, and `reject()` go away.
  - A duplicate subset's classifications are collected like any other subset's. Its block is skipped only for fields.
  - For sets, keep one `rejected: Vec<String>` of every word written in a rejected declaration (both the plural and the singular). Every "unknown" error checks it.
- **Lines saved:** about 50, plus two types.
- **Risk:** a schema built from a file with errors now contains a few more stages. That is acceptable, because the design says the schema is resolved "as far as possible."

**10. Delete: `Parents` and its redundant set**
- **Where:** `check/subsets.rs:13-70`
- **Problem:** `written` is redundant. Two declarations with the same written words resolve to the same `(set, qualifier)`, so the `resolved` set alone catches every duplicate. Also, `Parents` is defined in `subsets.rs` but used only from `names.rs`.
- **Proposal:** Move `bind` into `names.rs` as a function that takes a `&mut HashSet<(usize, String)>`.
- **Lines saved:** about 20.
- **Risk:** none.

**11. Simplify: the grammar walk**
- **Where:** `grammar.rs:97-247`, `concept.pest:164,174,176`
- **Problem:** `count`, `modifier`, and `collection` exist only to be unwrapped again in Rust. The walkers also build placeholder `Name { text: String::new(), .. }` values.
- **Proposal:**
  - Make those three rules silent (`_{}`), so the loops match `Rule::set_of`, `Rule::optional`, `Rule::seq`, and so on directly. This deletes `count_of`, `collection_of`, and `modifiers`.
  - Add a helper `child(pair, Rule) -> Option<Pair>` so `containment` and `classification` can be built in one expression, with `?` reporting an internal error instead of storing placeholders.
- **Lines saved:** about 40.
- **Risk:** low. `no_panic.rs` covers it.

**12. Simplify: owned data instead of borrowed lifetimes**
- **Where:** `Names<'a>`, `Block<'a>`, `Scope<'a>` (which holds `&Name`), `Classifications<'a>`, `Stage<'a>`, `Types<'a, 'source>`, `Parents<'a>`
- **Problem:** Seven types carry lifetimes borrowed from `Concept`. Guideline 2 says to own the parsed data.
- **Proposal:** Store indexes into `concept.state` and owned `String`s. The checker reads at most a few hundred names, so the copies cost nothing.
- **Lines saved:** about 20, mostly in signatures, and the code reads more easily.

**13. Simplify: one constructor for messages**
- **Where:** `errors/mod.rs:129`, `errors/checking.rs:8`, many `Some("...".into())` calls
- **Problem:** Two constructors (`error` and `check_error`) are used inconsistently, with `Some(... .into())` repeated throughout.
- **Proposal:** Use one `error(kind, at, message, hint: impl Into<String>)` plus `warning(...)`. Only `internal` has no hint, and it can build its `Diagnostic` directly.
- **Lines saved:** about 40.
- **Risk:** none. The message wording does not change.

**14. Simplify: small items**
- `lines.rs:151-201`: three nearly identical `lines.push` branches. Compute `depth` per case and push once. About 20 lines.
- `sections.rs:260-275, 347-352`: replace the `SECTIONS` table and its two searches with `const ALL: [SectionName; 5]` and a `keyword()` that matches on the variant. About 10 lines.
- `check/mod.rs:194-206`: `Form` repeats `Count`. Give `Count` two methods, `collection()` and `singleton()`, instead. About 12 lines.
- `lib.rs:75-90`: the closure that takes a `fn` pointer is clever. A `layout.section(name)` method plus a plain `match` reads better. About 8 lines.

**15. Structure: merge `lines.rs` and `sections.rs`**
- **Problem:** `01-parsing.md` describes one "layout reader" that owns both jobs. `tree()` is used only by `state`.
- **Proposal:** Merge the two into `layout.rs` (about 250 lines after item 14) and move `tree` to `state.rs`.
- **Risk:** none.

**16. Bugs: small**
- **Indented header gives two errors.** A first line of `  concept Publishing` produces both `LineOutsideSection` and `MissingHeader` (`sections.rs:299-305`, `:340`). No test covers `LineOutsideSection` at all.
- **Non-ASCII spaces count as indentation.** A non-breaking or ideographic space is accepted as indentation without a message, because `trim_start` strips all Unicode whitespace (`lines.rs:149`). Check for `' '` only.
- **Lists are accepted without a final `or` or `and`.** `a Status is Draft, Published` and `unique item, voter` parse (`concept.pest:181,185`). The list rule in `07-uniqueness.md` implies the final conjunction is required.
- **Repeats are accepted silently.** `unique item and item` passes (`rules.rs:344`), and two identical containment sentences produce two identical rules.
- **A wrapped `Rule:` line gets the wrong error.** It is reported as "not … a `Rule:` line" (`state.rs:296-316`).
- **Columns are counted after normalizing the text.** In a file written in decomposed form, every column after an accented letter is off by one (`lib.rs:55`).

**17. Tests**
- **Duplicated helpers:** `examples.rs` and `messages.rs` duplicate the code that lists the `.concept` files in a folder. Move it to `common::concept_files(dir)`. `layout.rs:15-18` re-implements `common::kinds`. About 20 lines.
- **Missing tests:** the bugs in items 1 to 6 and 16 each need one test, along with `LineOutsideSection` and modifier order. Also add one test that `.expected` output is the same after item 7. That is about 15 small tests, all using `with_state`.
- **Readability:** the long `assert_eq!(fields[i].ty, Type::…)` chains in `check_fields.rs` would read better compared against one `Vec<(&str, Type)>`.

## Top five
1. Fix the explicit singular that drops a collection field's qualifier: a silently wrong schema.
2. Fix the modifier order and the wrapped-classification line loss: wrongly accepted input.
3. Merge fields, `unique` lines, and warnings into one per-block pass (about 180 lines saved).
4. Use one policy for not repeating errors and delete the four rejected-name lists (about 50 lines).
5. Settle `--` in prose and classification type collisions, then add the 15 missing tests.

**How small it could get:** `src/` could go from about 3,270 lines to about **2,800 to 2,850** with no loss of clarity. Most of the saving is in `check/` (about 1,300 lines down to about 950). The 580 lines of message wording are fixed. Tests could go from about 2,060 to about 1,900 lines even after adding the new ones.

---

## GPT-6.2 Astra

---

Reviewed `deb0d5e` by tracing inputs through `spec::read`, the checker, and the existing tests. I did not run Cargo or modify files. The first two findings can produce a successful read with the wrong schema.

1. **Bug — One type name can acquire two meanings.** With parameter `[Status]`, put `a Status is Open or Closed` and `a previous Status` under `a set of Notes with`. The first field gets the classification type `Status`, while `previous` gets the member type of the parameter’s `Statuss` set. Register classification names against the existing type namespace and report the collision at the declaration. **Risk:** preserve legitimate reuse of the same classification on different sets. [classifications.rs:114](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/classifications.rs:114) · [types.rs:42](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/types.rs:42)

2. **Bug — An explicit singular discards a collection’s subset qualifier.** Declare `a set of People (Person)` and `a set of Verified People`. Inside another set, `a set of Verified People (Person)` resolves to all People. The explicit-singular branch passes only `Person` to the resolver, silently weakening the field’s membership promise. Replace the final plural word with its singular and resolve the entire phrase. If that spelling is disallowed, diagnose it. **Risk:** keep the existing one-word `People (Person)` case working. [types.rs:118](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/types.rs:118) · [check_fields.rs:125](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/check_fields.rs:125)

3. **Bug — Wrapped classifications can swallow source lines.** Under `a Status is`, indent `Open or Closed` one level, then indent `garbage` one further level. The reader joins the immediate child, accepts the classification, and never examines `garbage`. It also assigns `Open` and `Closed` positions on the `Status` line. Diagnose descendants of continuation lines and map joined tokens back to their physical lines. **Risk:** preserve valid wraps after both `is` and a comma. The current wrap test asserts values only. [state.rs:84](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/state.rs:84) · [state_lines.rs:170](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/state_lines.rs:170)

4. **Bug — One indentation error drops the rest of `state`.** Indent the first declaration, `a set of Notes`, four spaces and the next, `a set of Logs`, two. The reader reports the first indentation jump, uses that erroneous depth as the tree root, then stops at `Logs`. Everything after it disappears from the partial schema, including independent errors. Anchor the state tree at the section’s known content depth and consume every sibling. **Risk:** the existing indentation fixture expects one message per mistake; recovery should preserve that. [lines.rs:117](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/lines.rs:117)

5. **Bug — The grammar accepts repeated and reversed modifiers.** `a unique optional Email` and `a unique unique Email` both parse. The Rust walker reduces either sequence to flags, losing the evidence needed to report the mistake. Encode the decided order once in the grammar and share it between fields and classifications. **Risk:** `an optional unique Medal is Gold or Silver` must still parse, and collection modifiers must still reach their specific checker diagnostics. [concept.pest:31](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/concept.pest:31) · [grammar.rs:203](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/grammar.rs:203)

6. **Bug — A rejected classification can invalidate a later valid one.** On Notes, declare `a Status is Open or Closed`, then `a Mood is Open or Calm`. The shared `Open` rejects the second field, but `Mood` has already entered `schema.classifications`. A later `a Mood is Happy or Sad` on People now receives a second error derived solely from the rejected declaration. Check stage conflicts before publishing a new classification type. **Risk:** retain prior accepted definitions and the suppression of references to rejected stages. [classifications.rs:125](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/classifications.rs:125)

7. **Bug — A malformed header hides independent state syntax errors.** In an otherwise complete file, use `concept example` and put `???` directly under `state`. The early return on the header prevents the state grammar from running. Parse recognizable sections independently, then require a valid header to construct the concept and run semantic checks. **Risk:** semantic checks that depend on header parameters should remain suppressed. [lib.rs:58](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/lib.rs:58)

8. **Bug — Normalization changes reported source columns.** In `unique café and missing`, write `é` as `e` plus a combining accent and declare `café` as a field. The unknown-field diagnostic for `missing` points one character early because the whole file was normalized before positions were measured. Preserve original source offsets while normalizing identifier spellings. **Risk:** decomposed identifiers must still pass the grammar and compare equal to their composed spellings. [lib.rs:42](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/lib.rs:42) · [lines.rs:25](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/lines.rs:25)

9. **Structure — Build uniqueness constraints once in source order.** Field checking creates modifier constraints, then rule checking walks the written members and inserts line constraints among them using a cursor and field-name comparisons. Once field types are known, one ordered pass can emit both forms and validate each against the same scope. Keep the separate name and stage passes, which support forward references. **Estimated saving:** 25–45 source lines. **Risk:** preserve per-owner scope, singleton errors, and the optional-field warning specific to explicit `unique` lines. [fields.rs:140](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/fields.rs:140) · [rules.rs:76](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/check/rules.rs:76)

10. **Simplify — Construct each nonblank `Line` once.** The tab, odd-indent, and ordinary branches each allocate the same text and push nearly identical records. Compute the recovered depth in those branches, then construct the line once. Validate leading characters there too: two nonbreaking spaces before a declaration currently pass as two ordinary spaces because `trim_start` accepts both. **Estimated saving:** 12–20 lines. **Risk:** keep physical columns distinct from recovered indentation depth. [lines.rs:44](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/src/lines.rs:44)

11. **Test — Give generated state fragments a valid path into the checker.** The no-panic test assembles the header, sections, and state independently from random tokens. A malformed header short-circuits most of the pipeline. Keep some whole-file cases, but also put generated fragments inside `with_state` and mutate valid classification, collection, and subset examples. Assert that the intended parser or checker path was reached. **Risk:** retain malformed-layout coverage when moving cases into the valid wrapper. [no_panic.rs:52](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/no_panic.rs:52) · [common/mod.rs:13](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/common/mod.rs:13)

12. **Delete — Share fixture discovery across the two directory tests.** Both tests repeat the directory walk, extension filter, and sort, and both silently skip unreadable entries. A single `concept_files` test helper can fail with the offending path. **Estimated saving:** 8–12 test lines. **Risk:** keep fixture-specific assertions and snapshot updating in their respective tests. [examples.rs:9](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/examples.rs:9) · [messages.rs:13](/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/crates/spec/tests/messages.rs:13)

**Top five**

1. Enforce one meaning per type name.
2. Preserve the subset qualifier when resolving an explicit collection singular.
3. Check every wrapped classification line and preserve its location.
4. Recover later state declarations after an indentation error.
5. Enforce modifier order and multiplicity in the grammar.

**Size estimate:** roughly **3,150–3,250 production lines**, including the grammar and diagnostic wording, compared with 3,266 reviewed. I would keep the separate written and checked representations. The clearest savings are in repeated traversal and record construction; precise recovery and source locations are worth spending some of those lines on.

---

## Fable 5.2

# Code review, round 1: `spec` crate at `deb0d5e`

I could not run anything (`cargo` is not on my PATH), so every bug below is traced by reading and none is executed. Line numbers are file-relative; "saves" figures are rough.

## Ranked findings

**1. bug: unnamed collection fields resolve the wrong element** (`check/types.rs:118-131`)
- **Problem:** with an explicit singular, the qualifier is dropped. With a set whose plural is irregular, the field silently becomes a value type.
  ```text
  a set of People (Person)
  a set of Trusted People
  a set of Categories (Category)
  a set of Teams with
    a set of Trusted People (Person)   ← element is every Person
    a set of Categories                ← set of value type "Categorie", no diagnostic
  ```
- **Proposal:** look the last word up as a declared set's plural name first, as subset declarations do, and keep the qualifier. Strip `s` only when no set matches.
- **Risk:** changes one sentence of `02-checking.md` step 3.

**2. structure: recover by keeping, not by dropping and remembering** (`names.rs:26,94`, `classifications.rs:20-24,37-44,156-167`, `types.rs:83-102`, `subsets.rs:44-50`, `rules.rs:181-185,207-211`, `fields.rs:25,131`)
- **Problem:** `rejected_sets`, `rejected_fields`, `rejected_stages` and `Scope::DuplicateSubset` exist only to suppress follow-on errors. Coverage is also incomplete: `a set of Verified Usrs` plus a field `a Verified User` still gives two errors.
- **Proposal:** after reporting, keep the thing in the best-effort schema, so later references resolve.
  - Repeated classification value: register the deduplicated type.
  - Differing or shared values: keep the field, and add the stages that don't clash.
  - Missing singular: keep the set, with its name as its member type.
  - Duplicate subset: read it as a second block of the first.
- **Saves:** about 90 lines, four pieces of state, and both lifetimes on `Types`, which becomes a plain function over `&Schema`.
- **Risk:** a schema with errors is looser, so the docs must say it is only trustworthy with no errors. Some `.expected` files change.

**3. structure: give each subset one index, once** (`subsets.rs:72-139`; users at `fields.rs:22`, `rules.rs:40-43`, `warnings.rs:54`)
- **Problem:** the code finds a block's subset two ways: a `BTreeMap<Position, usize>` and a search by set name and qualifier. It also builds a three-part tuple list and sorts it by position.
- **Proposal:** push declared subsets in `names.rs` and store `Scope::Subset(index)`. When stages are collected, convert a declared subset to `Stage` or push a new one. `subsets.rs` merges into `names.rs` and `classifications.rs`.
- **Saves:** about 70 lines and one module.
- **Risk:** `schema.subsets` order becomes "declared, then undeclared stages", so tests asserting order change.

**4. structure: finish each block in one pass** (`rules.rs:13-123`, `warnings.rs:65-111`, `fields.rs:145-149`)
- **Problem:** uniqueness lines and field warnings each re-walk the written members and match them back to schema fields by name. `rules.rs:82-99` interleaves line and modifier uniques with a `next` cursor.
- **Proposal:** in `fields::check_block`, after the field loop, build uniques in member order (modifier or line). Emit keyword and value-type warnings where the field is resolved. Check set blocks before subset blocks, so inherited fields exist. `rules.rs` keeps only containment.
- **Saves:** about 120 lines, plus `Warnings`, `seen_values` and the cursor.
- **Risk:** `value_types` order becomes sets first, then subsets.

**5. bug: a jump on the first state line drops the rest of the section** (`lines.rs:119`)
- **Problem:** `tree` starts at the first line's depth, so later shallower lines end the loop. They are never read, and references to them then fail.
  ```text
  state
      a set of Flagged Notes     ← 4 spaces
    a set of Notes with
      a Title
  ```
  This gives `IndentationJump` plus a false "`Notes` is not a known set name".
- **Proposal:** start `nodes_at` at depth 0 and delete the `depth` line.
- **Risk:** none found.

**6. bug: lines under a value field get advice that cannot work** (`state.rs:46`)
- **Problem:** `a Title` with a line indented under it reports `MissingWith` ("Add `with`"), but `a Title with` is not a form.
- **Proposal:** call `block` only for collection fields; value fields use `no_block`.
- **Risk:** one `.expected` file may change.

**7. bug and simplify: modifier order, and the grammar walk** (`concept.pest:31-38`, `grammar.rs:118-125,168-218`)
- **Problem:** `(modifier ~ sp)*` accepts `a unique optional Phone` and `an optional optional Note`; `07-uniqueness.md:53` fixes the order. Separately, five helpers exist only to unwrap wrapper rules.
- **Proposal:** write `(optional ~ sp)? ~ (unique ~ sp)?`. Make `count`, `collection`, `value_field` and `collection_field` silent, so one loop in `field` and one in `declaration` see the parts directly.
- **Saves:** about 45 lines.
- **Risk:** a reversed order becomes a generic unrecognized line unless a hint is added.

**8. test: the no-panic test never reaches the state grammar or the checker** (`tests/no_panic.rs`)
- **Problem:** `read` returns before the state when the header fails (`lib.rs:59-60`). Random pieces almost never form a header followed by a `state` section, so only the layout code is exercised, despite the comment.
- **Proposal:** put the random lines inside `with_state`, and also mutate the eleven example files (drop, repeat or swap lines and words).
- **Risk:** it may find real panics, which is its purpose.

**9. simplify: a classification is a field** (`written.rs:121-128`, `grammar.rs:220-247`, `fields.rs:73-85,120-139`, `warnings.rs:84-108`)
- **Problem:** `Member::Classification` duplicates `optional`, `unique`, `name` and `at`, so five places handle the two in parallel.
- **Proposal:** `FieldKind::Classification { type_name, values }`.
- **Saves:** about 40 lines and one type.
- **Risk:** public `written` shape changes.

**10. bug: non-space whitespace passes as indentation** (`lines.rs:45,61`)
- **Problem:** `trim_start` removes all Unicode whitespace, and only tabs are checked. A line indented with no-break or ideographic spaces (U+00A0, U+3000) is accepted.
- **Proposal:** count leading `' '` only, and report any other leading whitespace with the tab message, reworded.
- **Risk:** none.

**11. bug: a classification type can reuse another type's name** (`classifications.rs:96-130`)
- **Problem:** in `concept Example [Item]`, `an Item is Draft or Final` is accepted. `Item` is then a member type in one place and a classification in another, against "a type name means one type". Singleton names are not checked against classification types either.
- **Proposal:** one error when a classification type equals a member type, parameter or singleton.
- **Risk:** adds a `Kind`.

**12. simplify: small deletions**
- `lines.rs:48-97`: four identical `Line` pushes. Compute `depth`, then push once (about 20 lines).
- `subsets.rs:15-18,56`: `Parents.written` is redundant with `resolved`, and wrong when a set name equals another set's member type. Keep one set (about 10 lines).
- `errors/`: four constructors (`error`, `check_error`, `warning`, `near_miss`) become two, and the "set"/"seq" match written three times becomes one helper (about 30 lines).
- `written.rs:139-142`: `RuleLine` is `Text`.
- `classifications.rs:15`: `Stage.value` only needs the text.
- **Risk:** none beyond formatting.

**13. test: one rule per test, one shared helper** (`tests/check_*.rs`)
- **Problem:** about fifty tests repeat `read(&with_state(..))`, `kinds(..)` and `schema.unwrap()`. Many check several rules (`fields_resolve_members_subsets_classifications_and_opaque_values`), against guideline 9's intent.
- **Proposal:** add `common::check(&[..]) -> (Schema, Vec<Kind>)`, split the compound tests, and add tests for items 1, 5, 6, 7, 10 and 11.
- **Saves:** about 150 lines.
- **Risk:** none.

**14. bug, low: smaller gaps**
- `lib.rs:59-60`: a malformed header hides every state error. Fixing `concept publishing` then reveals the rest.
- `state.rs:90-93`: names on a wrapped classification's continuation lines get the first line's number and a column past its end. No message uses them yet, but `written` is public.
- `rules.rs:125-163`: `unique item and item`, and `a unique Email` beside `unique email`, are recorded as written, with no warning.

## Top five

1. Fix collection element resolution: qualifier dropped, irregular plurals become value types (item 1).
2. Keep rejected things in the best-effort schema and delete all rejection tracking (item 2).
3. One index per subset; merge `subsets.rs` away (item 3).
4. Finish uniques and warnings in the fields pass (item 4).
5. Fix the dropped-lines bug in `tree`, and make the no-panic test reach the checker (items 5 and 8).

## Size estimate

`check/` could go from about 1,300 lines to about 850, and the crate from about 3,270 to about 2,700–2,800, with fewer types and no lifetimes in the checker. The messages (about 600 lines) are the floor and should not be compressed. Tests could drop from about 2,060 to about 1,900 after adding the missing cases.
