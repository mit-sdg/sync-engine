# Advisor round: the Rust generated from a concept

You are a design advisor. You may read files in the repository
(`/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon`, branch
`rust-engine`); do not edit, create, or delete files there, and do not commit.
Scratch work only under `/tmp/advisor-astra-codegen/`.

## Context

A Rust sync-engine for concept design. Each concept has a `.concept` file
(purpose, principle, state in SSF, actions, queries); the `spec` crate reads
it into a checked schema (`crates/spec/src/schema.rs`). The engine owns all
concept state, in memory, and every flow (a chain of actions and reactions)
is a serializable transaction; promises about the state are checked at
commit. Priorities: everything must be buildable, then performance, then a
minimal core. The lead designer also said an app's flows will need to run in
parallel.

Decided (read `notes/engine/04-codegen.md`): a build script generates Rust
from each `.concept` file through a `codegen` crate; classification stage
fields live in enum variants; one app crate, one module per concept, each
concept's code gets only `Tx<its own State>`. Background on SSF meaning is in
`notes/ssf/` (start at its README; `05-classifications.md`,
`06-singletons.md`, `07-uniqueness.md`, `08-identities.md`,
`09-sequences.md`, `10-set-field-fields.md`, `12-promises.md` matter most).

## Questions

1. **Parameters.** Proposed: each parameter (`[Author]`) becomes a newtype
   over one engine-wide opaque reference, `pub struct Author(engine::Ref)`.
   Is that right, given compositions will later pass one concept's identities
   into another concept's parameters, and given the wire encoding of
   identities in `08-identities.md`? What should `engine::Ref` and
   `engine::Id` be (size, contents), and does anything here limit
   performance or later design?
2. **The mapping table** in `04-codegen.md`, "What each SSF form becomes".
   What is wrong, missing, or awkward? In particular: stage enums with
   fields, nested classifications, subset members held in fields (checked at
   commit), set fields with pair fields, scoped unique lookups.
3. **Coupling to storage and transactions (decision 8, not decided).** The
   accessors assume in-memory rows as structs (`get(id) -> Option<&Post>`).
   With flows running in parallel (snapshots and optimistic concurrency, or
   something else), which accessor shapes keep the most freedom for the
   storage design without hurting the concept author's code? What would you
   change now?
4. Anything in the generated interface that will be hard to keep stable once
   the action syntax and compositions are designed.

Be concrete, with short Rust sketches where they help. Keep it under about
1,200 words. Reply in your response.
