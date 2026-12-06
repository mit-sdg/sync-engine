# Task: review round 1, the reading side

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Three reviewers read the `spec` crate at commit `deb0d5e`;
their reviews are in `notes/advisors/09-code-review/1-responses.md`. This task
applies the findings about **reading** (layout, sections, grammar, "what was
written", messages). A later task restructures the checker, so touch `check/`
only as needed to keep it compiling after the changes to `written.rs`.

Read `AGENTS.md` first, then skim the review file for context. The goal is
**simpler, shorter, clearer code**, plus the bug fixes below.

## Changes

### Layout (`lines.rs` + `sections.rs` → one `layout.rs`)

1. Merge `lines.rs` and `sections.rs` into `layout.rs`: lines, indentation,
   comments, the header line, and the sections. Move `tree` into `state.rs`,
   its only user.
2. Build each non-blank `Line` once: compute the recovered depth in each case
   (tab, odd indentation, normal), then push one record.
3. **Bug:** indentation may only be ASCII spaces. Today `trim_start` accepts any
   Unicode whitespace, so a no-break space (U+00A0) or an ideographic space
   (U+3000) passes as indentation. Report any leading whitespace that is not a
   space, once per line, with the tab message reworded to cover both
   ("indented with a tab or a non-standard space").
4. **Bug:** a jump on the first state line drops the rest of the section.
   `tree` starts at the first line's depth, so later shallower lines end the
   loop. Start at depth 0 so every line is read.
5. **Bug:** an indented header (`  concept Publishing` on line 1) gives two
   errors (`LineOutsideSection` and `MissingHeader`). Give one.
6. Replace the `SECTIONS` table and its searches with the `SectionName` enum:
   a `const ALL` array and a `keyword()` method that matches on the variant.

### State lines (`state.rs`)

7. **Bug:** wrapped classifications. Parse a line on its own first; if it
   parses, any lines under it that it cannot have are reported as unexpected
   indentation. Only when it fails to parse **and** ends in ` is` or `,`, join
   its children as a classification's continuation. Lines indented under a
   continuation line are reported as unexpected indentation, not dropped.
   Names on continuation lines get their own line and column: keep a table
   that maps offsets in the joined text back to (line, column).
8. **Bug:** lines indented under a value field (`a Title`) get "add `with`",
   which cannot work. Only declarations and set fields take a block; any other
   line reports unexpected indentation.

### Grammar (`concept.pest`, `grammar.rs`)

9. **Bug:** modifiers in a fixed order, each at most once:
   `(optional ~ sp)? ~ (unique ~ sp)?` for fields and classifications. Add a
   hint in `hints.rs` for `unique optional` and for a repeated modifier
   ("write `optional` before `unique`, each at most once").
10. **Bug:** a list of two or more values or fields needs its final `or` /
    `and`. `a Status is Draft, Published` and `unique item, voter` are
    rejected; `A or B`, `A, B, or C`, and `A, B or C` are accepted.
11. Simplify the walk: make wrapper rules silent where a rule exists only to
    be unwrapped (`count`, `modifier`, `collection`, `value_field`,
    `collection_field`, and so on), so the loops see the parts directly, and
    delete `count_of`, `collection_of`, and `modifiers`. Add a small
    `child(pair, rule)` helper. Never build placeholder names
    (`Name { text: String::new(), .. }`): a missing part is an internal error.
12. **Bug:** normalization shifts columns. Stop normalizing the whole file.
    Let names contain combining marks (`MARK` in `name_char`), and normalize
    (NFC) each name's text when the `Name` is built, so `café` written
    composed or decomposed is the same name while columns refer to the
    original text.

### What was written (`written.rs`)

13. A classification is a field: replace `Member::Classification` and the
    `Classification` struct with `FieldKind::Classification { type_name,
    values }` on `Field`, which already has `optional`, `unique`, `name`, and
    `at`.
14. Replace `RuleLine` with `Text`.
15. Update `check/` mechanically for 13 and 14 so it compiles and every test
    still passes. Do not restructure `check/`.

### Entry point (`lib.rs`)

16. **Bug:** a malformed header hides every state error. Always read the
    sections and state lines; build `concept` and run the checker only when the
    header is valid.
17. Replace the closure that takes a `fn` pointer with plain code (for example
    a small method on the layout that finds a section).

### Messages (`errors/`)

18. One constructor for errors, `error(kind, at, message, hint)`, and one for
    warnings; `internal` builds its own. Remove `check_error` and `near_miss`.
    One helper for the "set" / "seq" wording used in several messages. Wording
    stays the same, except the whitespace message in item 3.

## Tests

- `common`: add `concept_files(dir)` (fail with the path on an unreadable
  entry) and use it in `examples.rs` and `messages.rs`; use `common::kinds`
  everywhere instead of re-implementing it.
- `no_panic.rs`: today random files almost never get past the header, so the
  grammar and checker are barely exercised. Keep some whole-file cases, and
  add (a) random state lines inside `with_state`, and (b) mutations of the
  eleven example files (drop, repeat, or swap lines and words). Every case
  must produce no `Kind::Internal`.
- A test for every bug above, named after the rule.
- Regenerate the `.expected` files if wording or positions change, and review
  every change.

## Out of scope

- Restructuring `check/` (next task).
- How `--` comments interact with prose (waiting for a decision). Leave comment
  handling as it is.

## Rules of the road

Follow `AGENTS.md`. No new dependencies. Modules under about 300 lines. No
`unwrap`, `expect`, or `panic` in library code. Deterministic output. One
mistake, one message. No doc-file references in code comments. Use
`~/.cargo/bin/cargo`. Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test`, `clippy --all-targets`, and `fmt --check` pass with
no warnings; the eleven examples read and check with no diagnostics.

## Report back

Files changed, test count, the line count of every source file before and
after (the total for `crates/spec/src` was 3,266), and any judgment calls.
