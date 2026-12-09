# Task: SSF after the group meeting

Decided by the lead designer on 2026-12-09, after the group meeting (see
`notes/ssf/README.md`, "After the group meeting"). Three changes to the
language, each through the reader, the checker, code generation, the engine,
and every `.concept` file in the repository.

## 1. Classifications are spelled `that is`

```text
a Stage that is Open, Done, or Canceled
an optional Outcome that is Upheld or Dismissed
a workflow Stage that is Open or Closed
a Stage that is
  Draft, Submitted, InReview, Returned, or Accepted
```

The old `a Stage is Open, ...` is an error with a message that shows the new
spelling. Nothing else about classifications changes (values, subsets, stage
fields, signatures, wire names).

## 2. No containment sentences

`a Trusted User is Verified` at the top level of `state` is removed from SSF.
Remove the line form, its checks and warnings, its code generation, the
engine's commit check (the promise "containment holds"), and its part of the
stored schema and the compatibility rule. Writing one is an error whose
message says to state the rule in actions (or as a `Rule:` line).

## 3. Classifications only in a top-level block

A classification may be declared only in the block of a top-level set or seq,
not in a subset's block (a stage's or a plain subset's). So no stages inside
stages. Remove the nesting from the checker, code generation (stage-inside-
stage subsets and their "lies inside" records), the engine, and the stored
schema. Writing one is an error with a message.

## Everything else

- Update every `.concept` file (fixtures, examples, the forum, test concepts),
  the expected outputs (`UPDATE_EXPECTED=1 cargo test -p concept --test
  messages`, then review the diff), snapshot tests, and crate READMEs. Rewrite
  tests that used containment or nested stages so they still test what they
  were for, or delete them where the feature is gone.
- Message wording lives in `report/messages` (guideline 18). Add bad fixtures
  for the three new errors.
- If removing containment or nesting changes what is stored in a journal,
  bump the journal format (v6) and refuse older stores with the recreate
  message, as was done for v4 and v5; note it in `crates/persistence/FORMAT.md`.
  If nothing stored changes, don't bump.
- Keep code minimal: removing a feature should remove its code, not leave
  dead branches.

## Rules and done means

Follow `AGENTS.md`. No new dependencies. Don't commit, push, or edit `notes/`.
Workspace tests, clippy with `-D warnings`, `fmt --check`, docs; the forum's
fixture replay still 410 of 411; persistence tests five runs in a row. Report
what you removed (lines of code), the new messages, and whether the journal
format changed.
