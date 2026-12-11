# Agent instructions

The Rust sync-engine. Design notes are in `notes/`; start at `notes/README.md`.

## Commands

- `cargo test`: the default tests (about 40 s).
- `cargo test --workspace -- --ignored`: the long soak and replay tests
  (about 25 minutes); those marked "run in release mode" need `--release`.
- `cargo clippy --all-targets`: lint; keep it clean.
- `cargo fmt`: format.
- `UPDATE_EXPECTED=1 cargo test -p concept --test messages`: refresh
  `fixtures/concepts/bad/*.expected` after a deliberate change to message wording;
  review the diff.

## Code guidelines

The full list, with reasons, is in `notes/engine/code-guidelines.md`. In short:

1. Plain, safe, synchronous Rust: structs, enums, functions. A small trait or
   generic only when it removes real duplication.
2. Own the parsed data; locations are plain numbers.
3. Few dependencies, each with a written reason.
4. One job per module; ~300 lines is a signal to look again, not a limit.
5. Use SSF's words in code, notes, messages, and test names.
6. Keep "what was written" and the checked schema as separate types.
7. Errors are values, collected in source order, each with a stable `Kind`;
   nothing panics; suppress errors caused only by an earlier one.
8. Few, short comments. A doc comment says what the item is, without extra
   detail; leave out comments the code already says; a line comment says why,
   only where it is not obvious. Don't point to doc files unless the doc is the
   source of truth (for example `notes/ssf/` for SSF meaning).
9. Test real `.concept` text through `concept::read`.
10. Default `rustfmt` and `clippy`; no `unwrap`, `expect`, or `panic` outside tests.
11. No line-count target; justify growth by the rule or need it serves.
12. One owner per syntax rule: the layout reader owns indentation, the grammar
    owns line forms, the checker owns names.
13. One public entry point per crate; parser library types stay private.
14. No input or output in the core: text in, data out.
15. Enums over flags.
16. Deterministic output: declaration order, no hash-map order in output.
17. Only decided syntax: no code for undesigned features, no `utils` module.
18. All message wording lives in `report/messages` in `concept`.
