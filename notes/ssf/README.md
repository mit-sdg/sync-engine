# SSF: the agreed design

SSF (Simple State Form) is how a concept declares its state. Two files hold
the design:

- [introduction.md](introduction.md): the proposal, the source of truth for
  what SSF means. Sets and fields, parameters and singletons,
  classifications, subsets, uniqueness, relationships, the commit checks,
  what SSF doesn't promise, tempting mistakes, SSF as relations, and the Rust
  a concept becomes.
- [examples.md](examples.md): the complete concepts behind its examples,
  each accepted by the checker.
- [reference.md](reference.md): the finer rules for people writing concepts
  (names, value types, classifications, subsets, uniqueness, identities,
  singletons, sequences, collections), with the checker's diagnostics.
- [discussion.md](discussion.md): open questions, deferred ideas, and
  arguments worth bringing back, gathered from the early notes.

Commons is used only for realistic examples and as evidence of what
applications need, never as a precedent to copy. The earlier topic notes
(`01-concepts.md` to `13-rules-and-derived-values.md`) were folded into these
files on 2026-12-10; git history keeps them.

## Decisions since the group meeting

**2026-12-09** ([task](../engine/tasks/ssf-simplify.md)):

- **Classifications are spelled `that is`:** `a Stage that is Open, Done, or
  Canceled`. Read aloud, "a set of Flags with ... a Stage is Open" was broken
  English.
- **No containment sentences.** Nothing in commons used one; a rule like it
  belongs to the actions, or to a `Rule:` line.
- **Classifications only directly in a top-level set or seq,** so there are
  no stages inside stages.

**2026-12-10:**

- **Uniqueness stays in the state.** A `unique` line gives the engine an
  indexed lookup and a check at every commit; the actions keep the rule with
  their refusals. On a set it is a key; on a stage or subset it is a policy
  about members while they are in it.
- **Three shapes for relationships, as guidance:** data about one outside
  member goes on the parameter's set; a relationship a member can have any
  number of gets its own set; a few entries reached only through their owner
  can live inside the owner's row.
- **Time.** An action reads the current time from the engine: the time of
  the request, the same for every action in it, and never earlier than any
  committed time. It takes a `Time` as input only when someone chooses it (a
  due date, when a timer should fire) or to carry an earlier moment into a
  later request. There is no second, "real" clock inside a request.
- **Leaving out on purpose,** to keep SSF minimal: a reference that must share
  an owner with another field, uniqueness across several stages, and
  distinctness inside a seq (see the introduction, section 8).
