# Task: plain names in generated code

The generated code prefixes its own locals with `__` (`__store`, `__row`,
`__facts`, about 80 places in `concepts/examples/*.rs.expected`) to avoid
clashing with concept names. Most of it is unnecessary:

- SSF type names always start with an uppercase letter, so a lowercase local
  (`store`, `row`, `facts`, `flow`, `id`) can never be shadowed by a concept
  type, and a local named `row` does not clash with a field named `row`
  (`row.row` is fine).
- Clashes come only from (a) binding a concept's field names as locals by
  destructuring, and (b) concept type names that equal a std or engine name
  the generated code uses unqualified (`Option`, `Box`, …).

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`), in `crates/codegen` and the snapshots only.

- Use plain lowercase names for generator locals and closure parameters.
- Where a field is destructured, bind it to a plain local that is not
  produced from a concept name (for example `{ edit: value, .. }`).
- Keep the existing name-clash fixture compiling (it covers `Option`, `Box`,
  `Flow`, `State`, `Tx`, `Store`, `flow`, `id`, `row`, `value`, `facts`,
  `edit`); add any case the change needs.
- No `__` prefix anywhere in generated code.

Follow `AGENTS.md`. Use `~/.cargo/bin/cargo`. Do not commit, push, or edit
`notes/`. Done means `cargo test --workspace`, `clippy --all-targets`, and
`fmt --check` pass; snapshots regenerated and reviewed. Report the codegen and
snapshot line counts before (2,207 and 1,929) and after.
