# Advisor responses: singleton subsets

Responses to `ssf-02-singleton-subsets.md`, saved verbatim from each advisor's final reply.

---

## Opus 5.5

1. **Recommendation: A, viewed as a combination of existing forms rather than a new one.**

   The top level already has two independent choices. One is how many members: `a set of`, `an optional`, or `a`. The other is what kind of declaration: a top-level set (`Terms`) or a subset (`Root Folder`). `a Root Folder` is "exactly one" applied to a subset, and `an optional Final Policy` is "at most one" applied to a subset. Read this way, A costs nothing in language size. Banning it would be the arbitrary limit: every count would work on every declaration except one count on one kind of declaration.

   Further reasons:

   - **Deletion matches plain subsets.** Deleting a flagged note removes it from `Flagged Notes`, because membership is a property of the member. A final policy leaving `Final Policy` when it is deleted is the same rule. It is not automatic cleanup: nothing else is touched, and the "at most one" promise still holds. In the plain case, deleting the root fails the commit, which is the behavior you want.
   - **Subset features work unchanged.** `a Root Folder is Shared`, a field typed `a Final Policy`, and `Final Policy` as an action parameter type all work. Under B none of these can be written, and authors fall back to `Rule:` lines.
   - **It reads as the domain does.** "The root folder" describes a folder. B's `a Final with a Policy` makes up a noun for a pointer, and the noun reads badly.
   - **The generated Rust can be identical.** `root_folder() -> FolderId` and `final_policy() -> Option<PolicyId>`, plus setters. Only the notation and the deletion rule differ.
   - It also matches the team's earlier decision to keep this form.

2. **Risks and failure cases**

   - **Startup must create a member of another set.** `a Root Folder` needs a `Folder` with a required `Name` to exist by the first commit. The planned starting value covers one singleton. Here it must create a set member and mark it. Either starting values may return members as well, or the decided rule should say outright that a startup reaction (`Folders.createRoot`) is the only way.
   - **Silent loss in the optional case.**
     ```text
     an optional Final Policy with
       a markedAt Time
     ```
     `deletePolicy(p)` on the final policy succeeds, and the course quietly has no final policy. If that matters, the author wanted B's behavior: fail unless the action re-points. Document the choice as "membership disappears with the member; a reference blocks deletion." Both forms stay available, so authors choose.
   - **Name collisions with classifications.** With `a Status is Open, Resolved, or Archived`, writing `an optional Resolved Note` at the top level is ambiguous. It could declare a new subset that collides with the existing one, or limit `Resolved Notes` to at most one. Rule: a top-level declaration introduces a new qualifier. It cannot reuse a classification value or the name of an existing subset. Limiting the count of an existing subset is a different feature (see 4).
   - **Moving a mark takes two steps** (remove p1, add p2). That is harmless, because only the committed state is checked. Generated Rust should still offer a single `set_final_policy(p2)` so authors don't write the two steps by hand.

3. **What I would reject**

   **B as a replacement.** Its forms remain available anyway, so dropping A only takes something away. It loses subset types and containment. It makes deletion of a singleton subset behave differently from deletion of a plain subset. It forces made-up nouns like `Root` and `Final`. B's one advantage, that deletion is refused, is better gained by writing B where it is wanted than by banning A.

4. **Options the brief missed**

   - **Treat the count as orthogonal and state it once.** Define the top-level head as one of `a set of`, `a seq of`, `an optional`, or `a`, followed by a top-level set name or a subset name. That one sentence covers sets, singletons, plain subsets, and singleton subsets, and it shrinks the language description. One open question: is `a seq of Pinned Notes` (an ordered subset) intended? It falls out of the same rule. Decide on purpose whether to allow it.
   - **Limiting the count of a classification subset**, for example "at most one Open Window." It is out of scope here, but it is what authors will reach for after the collision rule in 2. A `Rule:` line is enough until a real application needs it.

---

## GPT-6.2 Astra

---

**Choose A.** Treat `a Root Folder` as an ordinary subset of Folders with exactly one member at commit, and `an optional Final Policy` as a subset of Policies with at most one member. This preserves a distinction that matters elsewhere in SSF. `a Root Folder is Shared` constrains the selected folder, and a field declared `a Root Folder` must hold a folder that currently has that role. Under B, a field of type `Root` would refer to the singleton record and follow its reference whenever the root changed. A field of type `Folder` would keep its identity but lose the root constraint. Neither expresses the original promise by itself.

Three cases need explicit semantics.

- **Startup.** A fieldless `a Root Folder` still requires a Folder. The engine cannot initialize this subset by creating an empty singleton member. Startup must select an existing Folder or create a valid Folder and select it in the same flow. If no folder is selected, the error should name `Root Folder`.
- **Deletion.** Specify that membership and `markedAt` belong to the marked policy and end with it. Deleting an optional Final Policy may therefore commit. Any surviving field that requires that policy to be a Final Policy still has to be cleared, if optional, or reassigned. The engine should report the broken field and roll back. For a plain Root Folder, deleting the root requires selecting a successor in the same flow.
- **Reassignment.** If an action moves Final from one policy to another, the new member needs its own `markedAt`. Likewise, moving Root to another folder can invalidate a field holding the old root even though both folders still exist. The commit error should identify that field. An implementation that silently retargeted it would change the meaning of a stored identity.

I would reject **B as a replacement**, while retaining it as an ordinary modeling choice. Use `an optional Final with a Policy` when deleting the selected policy should force an explicit decision to clear or redirect the selection. Use `an optional Final Policy` when finality belongs to the policy and may expire with it.

A further option is to declare an ordinary subset and constrain its size separately. That becomes attractive if SSF later needs general cardinality bounds. For exactly one and at most one, the existing articles and `optional` already express the constraint where readers look for it.

---

## Fable 5.2

## 1. Recommendation: A, with B still available

Keep singleton subsets (option A). B needs no decision, because its forms exist either way; the real question is whether to forbid `a Root Folder`.

- **It is a composition of forms the language already has.** The language has sets and singletons (`a set of` / `a`), and top-level sets and subsets (one word / two words). Three of those four combinations are legal. Forbidding the fourth is an arbitrary limit that a reader who knows `a Terms` and `Flagged Notes` would not expect.
- **Only A lets the rest of the language see the role.** Under A, `a Root Folder is Shared` and a field typed `a Root Folder` work. Under B the root is a value inside a record, so neither can be said except in a `Rule:` line.
- **Startup is easier under A.** A starting value for `a Root Folder` is a folder, which the engine creates and marks. A starting value for `a Root with a Folder` must reference a folder that does not exist yet.
- **The deletion difference is the existing subset-versus-reference difference.** A resolved note's `resolvedAt` already goes with the note. Keeping A lets the author choose:
  - Use a singleton subset when the role is a property that goes with the member.
  - Use a singleton holding a reference when deleting the member should be refused while it holds the role.

I would write `Final Policy` the second way: silently un-finalizing grading is the wrong outcome of a careless `deletePolicy`.

## 2. Risks

- **"At most one final" can be lost silently.** Under `an optional Final Policy`, an action that deletes policies without thinking about finality leaves the concept with no final policy and no error. The guidance above has to be in the proposal, or authors will pick A because it reads better.
- **"Fails only at startup" no longer holds.** Deleting the root folder in a request fails at commit. That is correct, but brief 1c's claim needs narrowing, because generated Rust cannot prevent it.
- **Seed-once returns, under both options.** Suppose folders have a required `Owner` from a parameter, so the implementation cannot supply a starting root. Then:
  - the only supplier is a `started` reaction;
  - that reaction runs on every restart, so `createRoot` makes a second folder and moves the mark;
  - an idempotent `ensureRoot` cannot be written, because reading the singleton before it is set is a fault.

  A member identity is not something deployment can "own", so this is the first real case for the deferred per-concept "just created" event, or for a non-faulting "is it set?" check during startup.
- **A lost indent changes meaning.** A field `a Root Folder` that loses its indentation becomes a valid declaration instead of an error. `a Terms` has the same weakness.
- **Fields on move.** With `an optional Final Policy with a markedAt Time`, moving the mark must supply a new `markedAt`.

## 3. What I would reject

- **B as a replacement.** It removes containment and subset typing for single-member roles, and pushes authors towards `a set of Root Folders` plus a prose rule.
- **Moving the mark as "take out, put in".** Generated Rust should offer one set-or-replace operation taking the new member and its fields, with clear only on the optional form, mirroring plain singletons. That removes the table's "moving" difference.
- **Making deletion of a marked member fail only for singleton subsets.** That would make them behave unlike every other subset.

## 4. Options the brief missed

- **Coexistence with stated guidance,** as recommended above. The brief frames A and B as exclusive.
- **A cardinality on an ordinary subset** ("at most one of Final Policies"). I would not add it: it is a new form for what `a` already says.
- **Naming rule.** The singleton subset uses the member type (`a Chair Person` for `People (Person)`), so no inflection is needed. A qualifier should not be allowed as both a singleton subset and a plural subset of the same set.
