# Task: unchecked client identities, as review notes

Decided: `notes/compositions/02-language.md`, section 9 (the flow tree lists
"each client identity that reaches another concept's action without a
membership test on its path"). Read `AGENTS.md` and
`crates/composition/README.md`. The code is `crates/composition/src/flow/identity.rs`
and `identity/{proof,value}.rs`.

The forum's compositions (`crates/forum/app/`, on the branch being merged)
produce 35 `UncheckedClientIdentity` warnings. They show three problems with
the analysis, not with the forum:

1. **It is a warning.** The language has no way to answer it, so a real app
   carries warnings forever. It belongs in the flow tree, where review sees
   it, and nowhere else.
2. **It repeats.** `purgeItem` passes `item` to `Trashing.purge`, and the
   fourteen cleanup reactions that `purge` sets off each report the same
   identity again (16 entries for one fact).
3. **It does not see through views.** `check publicTarget(target) otherwise
   NotFound`, where `publicTarget` tests `target is a Posting.Post and
   readable(target)` and `readable(post)` holds `exists Posting.getPost(post)`,
   is a test of `Posting.Posts` for that kind; the analysis misses it.

## What to build

1. Remove the `UncheckedClientIdentity` diagnostic kind and its message; the
   flow tree keeps its "unchecked client identities" section.
2. One entry per request, input path, and kind: at the first action the
   identity reaches without a test, followed by the number of further calls
   it reaches in what that action sets off, for example
   `item reaches Trashing.purge (item) without a test of Posting.Posts
   [8:51:3], and 14 calls in the reactions it sets off`.
3. A view used as a condition (in a `check`, a `where`, an `if`, or another
   view's condition) carries its tests to its arguments: when the view holds,
   each parameter its body tests (by `in`, `exists`, a one-row lookup, or a
   view it calls, through `and`, and through `or` only where every
   alternative tests it, kind by kind after `is a`) counts as tested for the
   argument passed. Compute each view's summary once.

## Test files

`fixtures/compositions/bad/flow-hints.composition` and its snapshot: an
identity tested through a view (no entry), through one alternative of an
`or` (an entry for the other kind), and a cascade (one entry with a count).
Update the example app's `flow-tree.expected` if it changes.

## Rules

Follow `AGENTS.md`. No new dependencies. Do not commit, push, or edit
`notes/`. Stay inside `crates/composition` and `fixtures/compositions`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D
warnings`, `fmt --check`, `cargo doc --workspace --no-deps` pass with no
warnings.

## Report back

The new entries for the bad fixture, line counts, and judgment calls.

## Addendum (2026-12-07): two more, from the forum port

4. **A concept's own member, answered by that concept, is a member.** When a
   query of concept C answers an identity of one of C's own sets (for
   example `node = Conversing.getNodeByItem(post)`), that identity counts as
   tested for that set, both here and for `ConditionNotFound`, until the
   path writes to C. A concept that answers a non-member of its own set is
   a concept bug, and the generated member check still faults at run time.
   The forum then drops tests such as `node in Conversing.Nodes and not
   Conversing.hasChildren(node)` (posts.composition:42, 69;
   notifications.composition:22; purge.composition:20).
5. **A field answered under its own name.** `answer (user, account.username,
   account.email, profile)` answers `username` and `email`, as a field passed
   to a call fills the part of the same name (language section 3). Today
   this reads "This is not a step." (profiles.composition:50,
   auth.composition:55, roles.composition:35).

Update the language note's examples if needed is not your job; list what
you changed in the report.
