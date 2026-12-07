# Task: the forum crate, and its access concepts

Plan: `notes/engine/forum-port.md`. Concept changes for the port:
`notes/compositions/drafts/concept-changes-before-after.md` (decided by the
lead designer: the forum is a typed identity through a Hosting concept;
sessions are token values; concepts drop their own "not found" refusals for
their own identities; lookups are `optional` queries; closed sets of strings
become classifications). Read `AGENTS.md`, `notes/spec/01-concept-file.md`,
`notes/spec/02-actions-and-queries.md`, `crates/examples/README.md` (the
pattern to follow: a build script generating each concept's module, and a
hand-written implementation next to it), and `crates/engine/README.md`.

Work in the separate worktree `/mnt/dev-temporary/sync-engine/worktrees/forum`
(branch `rust-engine-forum`), with
`CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/forum`. Scratch
under `/mnt/dev-temporary/sync-engine/scratch/`. Commons is read-only at
`~/Dev/commons`.

## What to build

1. **`crates/forum`:** the application crate for commons' forum. A build
   script generates the concepts' modules from `apps/forum/concepts/`; one
   module per concept with its implementation (`<concept>::<Concept>`
   implementing the generated `Actions` and `Queries`) and its `values`
   (each value type implements `engine::wire::Wire`).
2. **Five concepts** in `apps/forum/concepts/`, each a `.concept` file
   translated from commons' `design/concepts/<Name>.md` (keep its purpose,
   principle, state, actions, refusals, and queries; apply the decided
   changes), with a Rust implementation ported from commons'
   `src/concepts/<name>/`:
   - **Hosting** (new): owns the forum identity; `ensureForum()` creates it
     once; `forum() : (Forum)`.
   - **Authenticating:** accounts, credentials, and sign-in. Store password
     verifiers, never passwords; use one well-known password-hashing crate
     (state the reason in `Cargo.toml`'s comment and the crate README).
   - **Sessioning:** token values from the store's secure entropy; expiry
     by the flow's time.
   - **Profiling** and **Roling** (roles, capabilities, grants in a context).
3. **Tests:** port each concept's commons test (`tests/concepts/<name>.test.ts`)
   to Rust tests through the generated traits, keeping every behavior they
   check, adapted where a decided change applies (say where).

## Rules

Follow `AGENTS.md` (few, short comments; no `unwrap`, `expect`, or `panic`
outside tests). No dependencies beyond the workspace crates and the one
hashing crate. Do not commit, push, or edit `notes/`. Where commons' spec and
implementation disagree, follow the implementation (it is what the fixtures
recorded) and list it.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D
warnings`, `fmt --check`, `cargo doc --workspace --no-deps` pass with no
warnings; the five `.concept` files read with no diagnostics.

## Report back

The five `.concept` files' actions and queries (signatures only), every
adaptation from commons, line counts, and judgment calls.
