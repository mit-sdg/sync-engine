# Task: the `app` crate (reading and checking `.app` files)

Decided: `notes/compositions/01-application-file.md` (the specification of
this task) and `notes/compositions/03-naming-and-crates.md`. Also read
`AGENTS.md`, `crates/source/README.md`, and `crates/concept/README.md` (the
reader to imitate: layout, grammar with pest, checking, messages, snapshots).

Work in `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon` (branch
`rust-engine`). Create `crates/app`; add test files; do not change `concept`
or `source` beyond a small, justified addition.

## What it reads

```text
app Blog

concepts
  Accounting
  Posting [Author = Accounting.User]
  Publishing [Item = Posting.Post]
  Flagging [Reporter = Accounting.User, Target = Posting.Post or Commenting.Comment]
  Categorizing as Topics [Item = Posting.Post]
```

One public entry point that takes the `.app` text and the checked concept
schemas (by concept name), and returns the checked app (its name; each
instance: its name, its concept, and for each parameter the one or more owned
types that fill it, all with positions) plus diagnostics.

## What it checks

- every concept named exists; instance names (the concept's name, or the `as`
  name) are unique;
- every parameter of each concept is filled exactly once; a name in brackets
  that is not a parameter of that concept is an error;
- each filling type is written `Instance.Type`, names an instance in this
  file, and is the member type of a top-level set that instance's concept owns
  (not a parameter's set, not a subset, not a value type); `or` lists name
  distinct types;
- no unbound parameters (decided).

Layout and diagnostics come from `source`; message wording lives in this
crate's own messages module, in the existing style (stable kinds, hints).

## Test files

- `concepts/examples/`: add two small generic concepts the example app needs,
  `Accounting` (owns users) and `Posting` (owns posts, with an author
  parameter), in the decided `.concept` form; they read with no diagnostics.
- `apps/examples/Blog.app`: an app over the example concepts, reading with
  no diagnostics.
- `apps/bad/*.app` with `.expected` snapshots: one line per diagnostic kind.
- Rust tests for the checked shape, through the public entry point.

## Rules

Follow `AGENTS.md` (few, short comments; no `unwrap` in library code; one
public entry point). The only dependencies are `source`, `concept`, and
`pest` (already used). Do not commit, push, or edit `notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D
warnings`, `fmt --check`, `cargo doc --workspace --no-deps` pass with no
warnings.

## Report back

The public API, the checked types, the diagnostic kinds, line counts, and
judgment calls.
