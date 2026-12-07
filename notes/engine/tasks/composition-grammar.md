# Task: the `composition` crate, step 1: reading (grammar and written model)

Decided: `notes/compositions/02-language.md` (the specification: read it all;
sections 2 to 8 define the syntax) and
`notes/compositions/03-naming-and-crates.md`. Also read `AGENTS.md`,
`crates/source/README.md`, and `crates/concept/README.md` (the reader to
imitate). The 32 worked examples are in
`notes/compositions/drafts/language-v12-examples.md` (the "After" blocks).

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Create `crates/composition`; add test files.

## Scope of this step

Reading only: text to a positioned **written model** of every form, with
syntax diagnostics. Checking names and types against the app and the concept
schemas is the next step; leave a clean place for it (as `concept` separates
what was written from the checked schema).

- **Forms:** `reaction` (`when` or `after`, with `or` between triggers;
  `when started`; `where` and `then` as one line or an indented block),
  `request` (inputs with `optional`, types, defaults, `as` local names;
  `at "address"`; steps), `view` (signature header with `optional` fields;
  `reads A, B` in place of a body; body facts; nested fields; `order by`,
  `limit`, `offset` last), `computation` (full signature), `constant`.
- **Steps:** calls with `on Code: <step>` handlers; `name = …` with
  `otherwise Code | none`; taking a row apart; `check … otherwise Code`; `if`
  / `else if` / `else`, including `if name = … where …`; `for each … where`
  blocks; `answer (…)`, `answer <call>`, `fail Code`, `commit error Code`.
- **Expressions:** calls (labelled arguments, bare names, `c.item`, one
  unlabelled argument), fields, literals, lists, `none`, `now`, `is`, `is
  not`, `is a` / `is an`, `<` `<=` `>` `>=`, `and` / `or` / `not`,
  parentheses, `in` (lists and `Concept.Set`), `exists` / `no`, lists
  `(each x in … where … select …)`, `count` / `sum` / `min` / `max` /
  `distinct` / `first`.
- **Lines:** layout from `source`; `--` comments outside string literals;
  continuation as section 2 states (open brackets; `and` / `or`; a suffix
  `otherwise` or `on Code:`; `at "address"`), decided by grammar, not by a
  word at the start of a line (`on = x` and `answer = x` are naming lines);
  words of the language are words only where they act.

Use pest for line forms, as `concept` does; diagnostics in this crate's own
messages module, in the existing style. Every syntax mistake gets a message
(extra messages after a mistake are fine; clean code first).

## Test files

- `compositions/commons/`: the After block of each of the 32 worked examples
  as its own file (and the shared declarations); every file reads with no
  diagnostics. They name commons' concepts, which is fine: this step does not
  check names.
- The examples in `02-language.md` as a second set.
- `compositions/bad/*.composition` with `.expected` snapshots: one line per
  syntax diagnostic kind.
- A test that random input never panics, as `concept` has.

## Rules

Follow `AGENTS.md` (few, short comments; no `unwrap` in library code; one
public entry point; plain owned data). Dependencies: `source`, `pest`. Do not
commit, push, or edit `notes/`. If the specification is ambiguous or seems
wrong somewhere, choose the reading closest to its examples, list it, and
keep going.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D
warnings`, `fmt --check`, `cargo doc --workspace --no-deps` pass with no
warnings.

## Report back

The written model's types, the diagnostic kinds, line counts, every place the
specification was ambiguous and how you read it, and judgment calls.
