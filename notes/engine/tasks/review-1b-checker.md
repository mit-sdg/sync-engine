# Task: review round 1, the checker

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Three reviewers read the `spec` crate; their reviews are in
`notes/advisors/09-code-review/1-responses.md`. An earlier task already applied
the findings about reading: a classification is now
`FieldKind::Classification`, `Rule:` lines are `Text`, and `errors/` has one
`error` constructor and one `warning` constructor. This task restructures
`check/` and fixes the checker bugs.

Read `AGENTS.md` first, then the reviews, then `notes/engine/02-checking.md`
(what the checker must do). The goal is **fewer passes, fewer types, less
bookkeeping**, with the same behavior except for the changes listed here.

## The shape after this task

```text
check/mod.rs            check(): names → classifications → fields → containment;
                        collects Rule text; computes value_types from the schema
check/names.rs          parameters, sets, singletons, and subset declarations
check/classifications.rs classification types and stages
check/fields.rs         one pass per block: fields, uniques, field warnings
check/types.rs          resolving type words and collection elements
check/containment.rs    containment sentences (was rules.rs)
check/warnings.rs       small warning functions called from the passes above
```

`subsets.rs` and `rules.rs` go away. Aim for `check/` at about 900 lines
(about 1,300 today).

## Changes

### 1. One index per block (names.rs)

- `Scope` becomes `Set(usize)`, `Singleton(usize)`, and
  `Subset { set: usize, subset: usize }`, where `subset` indexes
  `schema.subsets`. `names.rs` pushes each declared subset into
  `schema.subsets` as soon as it is bound (`Plain` or `Singleton`), so no
  position map is needed. Delete `BTreeMap<Position, usize>`, `Parents`, and
  `Scope::DuplicateSubset`. `Scope` holds no borrowed data.
- A duplicate is found by looking for the same `(set, qualifier)` in
  `schema.subsets`; the separate "written words" set is redundant.
- Replace `Form` with two small functions on a `Count`:
  `collection(count) -> Option<Collection>` and
  `singleton(count) -> Option<SingletonCount>`.
- The accidental-subset warning moves here, where the subset's parent is
  bound (every set is known by then).

### 2. Keep things instead of tracking rejections

Report a mistake once, then keep what was written in the best-effort schema so
later references resolve and give no second message.

- **A repeated declaration** (the same set, singleton, or subset twice) is
  reported once and its block gets the **first** declaration's scope. The
  classification pass reads every block; the fields pass reads only the first
  block of each scope, so the repeated block's fields give no messages.
- **A classification that breaks a rule** keeps its field
  (`Type::Classification(name)`) and still adds every stage that does not
  clash:
  - repeated value (`Open or Open`): register the type with each value once;
  - values differ from the type's first use: keep the first definition; the
    field still has the type;
  - a value already a stage of the same set: report it, and add the other
    values.
- **A rejected set declaration** (reserved parameter name, duplicate member
  type, missing singular) still has no scope. Keep one list,
  `rejected: Vec<String>`, of the words it wrote (its plural name, and its
  member type if one was written or derived). Every "unknown" error checks the
  list first, and only when the lookup has failed.
- Delete `rejected_sets`, `rejected_fields`, `rejected_stages`, `reject()`,
  the `Classifications` and `Stage` types, and both lifetimes on `Types`
  (make it plain functions over `&Schema` and the rejected list, or a small
  struct with no lifetime beyond one borrow).

### 3. Classifications and stages (classifications.rs)

- Stages go straight into `schema.subsets`. When a classification value names
  a subset already declared on the same set: if it is `Plain { Set }`, turn it
  into `Stage { classification }`; if it is a seq or singleton subset, report
  `StageDeclaration` and turn it into a stage anyway; if it is already a
  stage, report `SharedStageValue`. Otherwise push a new stage subset.
- `schema.subsets` order becomes: declared subsets in source order, then
  undeclared stages in source order. Update the doc comment on
  `Schema::subsets` and any tests that assert the old order.
- **Bug:** a classification type may not share a name with a set's member
  type, a parameter, or a singleton. Today `a Priority is Low or High` beside
  `a set of Priorities (Priority)` is accepted, and later `a Priority` fields
  silently resolve to the member type. Report a new error,
  `ClassificationTypeCollision`, at the classification's type name, whichever
  is written first. Keep the field and stages (rule 2), so there is no second
  message. The same classification reused with the same values on several
  sets stays valid.

### 4. One pass per block (fields.rs)

`check_block` already has each written line and its resolved type side by
side. Do everything for the block there, in source order:

1. For each field: the name, the duplicate check (against the block's names
   and the inherited names), the keyword-like warning, the type, the
   value-type warnings (`NearValueType`, `ImplicitSetSingular`, each value type
   warned about once per concept), the `unique` modifier, and the `with` block
   of a set field (recursive).
2. Collect `unique` lines as they come; keep one ordered list of pending
   uniques (`Modifier(name)` or `Line(&UniqueLine)`), so the result keeps
   source order with no cursor.
3. After the loop, resolve the pending lines against the block's fields and
   the inherited fields. Forward references inside a block keep working.

The block keeps every **written** field name, including fields whose type
failed: a `unique` line naming such a field is dropped with no message (its
declaration already has one). A subset inherits the names and the fields of
its set, so check set and singleton blocks first, then subset blocks, each in
source order.

Delete the rules-pass and warnings-pass re-walks, `set_members`'s repeated
scan, the `next` cursor, the `peekable` matching, the `Warnings` struct, and
`record_value_types` in the fields pass. `mod.rs` computes `value_types` once
from the finished schema, in schema order (sets, singletons, subsets, each
field in order, collection elements and their `with` fields included). Update
the doc comment on `Schema::value_types`.

**Bugs to fix in this pass:**

- `unique item and item`: report a new error, `RepeatedUniqueField`, at the
  second name; the line is still recorded, with each field once.
- The same fields made unique twice in one block, in any order and by any mix
  of modifier and line (`a unique Email` plus `unique email`, or
  `unique a and b` plus `unique b and a`): report a new error,
  `RepeatedUnique`, at the second; record it once.

### 5. Collection elements (types.rs)

**Bug:** for a collection field with no written name, the element type comes
from the written words with **only the last word** replaced:

- by the explicit singular, if written: `a set of Verified People (Person)` →
  `Verified Person` → `SubsetMember`. Today the qualifier is dropped and the
  field holds all People;
- otherwise, if the last word is a declared set's plural name, by that set's
  member type: `a set of Categories` beside `a set of Categories (Category)`
  → `Category`. Today this becomes the value type `Categorie`;
- otherwise by the last word minus a final `s`; with no `s`, the existing
  `MissingCollectionSingular` error.

If a singular is written and the last word is a declared set's plural name,
the singular must be that set's member type (`a set of People (Human)` beside
`a set of People (Person)`); otherwise report a new error,
`CollectionSingularMismatch`.

### 6. Containment (containment.rs)

Same rules as today, without the rejected-stage checks (stages are now kept).
**Bug:** the same containment sentence written twice: report a new error,
`RepeatedContainment`, at the second, and record it once.

### Messages

Put each new message next to its neighbors (`errors/checking.rs` for names,
classifications, and fields; `errors/rules.rs` for uniqueness and
containment), in the same style, with a hint that says what to do. New kinds: `ClassificationTypeCollision`,
`RepeatedUniqueField`, `RepeatedUnique`, `CollectionSingularMismatch`,
`RepeatedContainment`.

## Tests

- Add `common::check(lines: &[&str]) -> (Schema, Vec<Kind>)` (runs
  `with_state`, unwraps the schema) and use it across the `check_*` tests.
- Split compound tests into one rule per test, named after the rule. Compare
  a block's fields against one `Vec<(&str, Type)>` instead of long chains of
  `assert_eq!`.
- Rename `check_rules.rs` to `check_uniques.rs` and `check_containment.rs` if
  that splits naturally; keep `check_subsets.rs` for subsets and stages.
- A test for every bug and new error above, plus:
  - a duplicate subset whose block declares a classification: references to
    its stages give no error, and its fields give no messages;
  - a classification with a repeated value, or with values that differ from
    the first use: later references to its stages give no error;
  - a rejected set (missing singular): its subsets and member references give
    no second error.
- Regenerate the `.expected` files if wording or positions change, and review
  every change. Positions should not move.

## Out of scope

- Whether a stage of a classification declared on a subset also inherits that
  subset's fields (waiting for a decision). Keep today's rule: a stage
  inherits only its top-level set's fields.
- `--` comments in prose (waiting for a decision).
- The reading side (`layout.rs`, `state.rs`, `grammar.rs`, `concept.pest`),
  except for bugs you find, which you should report rather than fix.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. Modules under about 300 lines. No
`unwrap`, `expect`, or `panic` in library code. Deterministic output (no
hash-map order in output). One mistake, one message. No doc-file references in
code comments. Use `~/.cargo/bin/cargo`. Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass with
no warnings; the eleven examples read and check with no diagnostics.

## Report back

Files changed, test count, the line count of every file in `check/` before and
after, any `.expected` changes and why, and any judgment calls.
