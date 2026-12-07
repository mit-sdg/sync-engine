# Task: rename `spec` to `concept` and `examples-app` to `examples`

Decided: `notes/compositions/03-naming-and-crates.md`. Read it and
`AGENTS.md`.

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`).

## What to do

1. **`crates/spec` becomes `crates/concept`,** package and library name
   `concept`. Every `spec::` path, dependency, and build reference follows
   (`codegen`, `examples`, tests, build scripts). Its public entry point reads
   as `concept::read(text)`. Where a type or module inside the crate would now
   read oddly (`concept::concept::…`), pick the plain name and say what you
   chose.
2. **`crates/examples-app` becomes `crates/examples`,** package name
   `examples`.
3. **READMEs** (root and crates) and **`AGENTS.md`** say the new names
   (`AGENTS.md`'s command list and guideline 18: message wording lives in
   `report/messages` in `concept`). Describe each crate on its own terms; no
   "formerly" in READMEs.
4. **The eleven `concepts/examples/*.concept` files** write signatures with no
   space before parentheses (`publish(Item) : (publishedAt: Time)`), the
   decided style; the reader already accepts both. Do not touch
   `concepts/bad/` (its snapshots pin columns). Regenerate the code snapshots
   if any change.

Do not change behavior. Do not edit `notes/` (I update the notes).

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D
warnings`, `fmt --check`, and `cargo doc --workspace --no-deps` pass with no
warnings; `rg -n '\bspec::|examples-app|examples_app' crates` finds nothing
left over (apart from deliberate mentions you list).

## Report back

The files touched, any name you chose, and anything left mentioning the old
names.
