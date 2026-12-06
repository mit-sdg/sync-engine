# Advisory brief 2: singleton subsets

This is the next question in the same conversation. The background from brief
1 still applies, and so does the singleton decision from briefs 1, 1b, and 1c,
summarized below. Do not read any other file, run other commands, or search.
This is analysis only: do not edit, create, or delete any files, and do not
write code. Answer directly in your reply.

---

## What was decided about singletons

- `a Terms with …` means exactly one in every committed state. An empty store
  is never a committed state, because startup is the first commit.
- `an optional Terms with …` means absence is a real state that the concept's
  actions must handle.
- **Startup is a flow,** run on every start before any request is served, and
  triggered by a `started` event that reactions respond to. A missing plain
  singleton is filled at the start of that flow: from a starting value supplied
  by the Rust implementation, or as an empty member if every field can be
  empty. If startup commits without a plain singleton, it rolls back and the
  server does not open.
- Plain singletons cannot be cleared.

## The question

Today's notation also has **singleton subsets**: a subset with only one
member, declared at the top level with `a` and two capitalized words:

```text
a set of Folders with
  a Name
  an optional Parent Folder

a Root Folder                  ← one of the Folders is the root
```

Another example is "at most one grading policy is final":

```text
a set of Policies with
  a Name
  a Version

a Final Policy                 ← one of the Policies is final
```

Should singleton subsets stay, under the new singleton meanings? Or should
they be replaced by a singleton holding a reference?

### Option A: keep singleton subsets, with the singleton meanings

```text
a Root Folder                  ← exactly one folder is the root, in every committed state
an optional Final Policy       ← at most one policy is final
an optional Final Policy with  ← fields that only the final policy has
  a markedAt Time
```

- A plain singleton subset needs a member from the end of startup. A startup
  reaction, or the implementation's starting value, must create the root
  folder and mark it.
- Membership is a property of the member itself: "this folder is the root".

### Option B: drop singleton subsets; use a singleton with a reference

```text
a Root with                    ← instead of: a Root Folder
  a Folder

an optional Final with         ← instead of: an optional Final Policy
  a Policy
  a markedAt Time
```

- This uses only forms that already exist.
- The reference gets the ordinary promise that it holds a member of its set.

### Where they behave differently

| | A: singleton subset | B: singleton with a reference |
| --- | --- | --- |
| Reads as | "the root folder": a property of one folder | a named pointer to a folder |
| Familiar from | Alloy (`one sig Root extends Folder`, `lone sig`) | ordinary records |
| Deleting the final policy (the optional case) | it silently stops being final; the singleton becomes absent | the commit fails unless the action also clears or re-points `Final` |
| Deleting the root folder (the plain case) | the commit fails, because the root must exist | the commit fails, because the reference must hold a folder |
| Moving the mark from p1 to p2 | take p1 out, put p2 in (at most one is checked at commit) | change one reference |
| Fields specific to the marked member | `an optional Final Policy with a markedAt Time` | on the singleton: `an optional Final with a Policy, a markedAt Time` |
| Language size | one more form | nothing extra |

Both store the same thing physically: at most one row holding one member's
identity. The choice is about notation and deletion behavior.

Things to consider:

- The team's earlier design discussion deliberately kept a singleton-subset
  form ("an element Root Folder picks out one folder as the root").
- Indentation already distinguishes a top-level singleton (`a Terms`) from a
  field (`a Terms`). The same applies to `a Root Folder` at the top level
  versus as a field typed by that subset.
- How a membership condition reads in an action, for example `where policy is
  the Final Policy` against `where policy is final's policy`. Action syntax is
  not designed yet, so treat this lightly.
- Interaction with containment sentences (`a Root Folder is Shared`) and with
  subset-typed fields (`a Root Folder` as a field type).

---

## What to send back

1. Your recommendation (A, B, or something else), with reasoning.
2. Risks and failure cases. Be concrete.
3. What you would reject, and why.
4. Any option this brief missed.

Keep the answer under about 600 words. Reply in your response; do not write
files.
