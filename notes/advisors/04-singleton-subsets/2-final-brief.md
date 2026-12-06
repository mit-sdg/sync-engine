# Advisory brief 2b: singleton subsets, final check

This is a short follow-up to brief 2, in the same conversation. Do not read any
other file, run other commands, or search. This is analysis only: do not edit,
create, or delete any files, and do not write code. Answer directly in your
reply.

All three advisors recommended keeping singleton subsets (option A), with a
singleton holding a reference kept as an ordinary alternative. Their points
were combined into the version below.

## Final version

### One rule for the top level

Every top-level declaration combines two independent choices:

| How many | | What kind |
| --- | --- | --- |
| `a set of` | any number | a top-level set: `Notes`, `Terms` |
| `a seq of` | any number, in order | a subset: `Flagged Notes`, `Root Folder` |
| `an optional` | at most one | |
| `a` | exactly one | |

Any count can go with any kind:

```text
a set of Notes                 ← a set
a set of Flagged Notes         ← a subset
a seq of Pinned Notes          ← an ordered subset
a Terms with …                 ← a singleton
a Root Folder                  ← a singleton subset: exactly one
an optional Final Policy       ← a singleton subset: at most one
```

A singleton subset is a real subset, so containment (`a Root Folder is
Shared`) and subset-typed fields (`a Root Folder` as a field type) work.

### Choosing a singleton subset or a singleton with a reference

| The role… | Write | When the member is deleted |
| --- | --- | --- |
| goes with the member | a singleton subset: `an optional Final Policy` | the role disappears with it |
| should block deleting the member | a singleton holding a reference: `an optional Final with a Policy` | the commit fails unless the action also clears or moves `Final` |

For a plain singleton subset, deleting the member always fails at commit unless
the same action marks a new one.

### Rules

1. **Startup.** A plain singleton subset needs a member from the end of
   startup. It comes from a starting value from the implementation, which is a
   new member that the engine creates and marks, or from a startup reaction
   such as one calling `Folders.ensureRoot()`.
2. **Idempotent startup actions.** A startup reaction runs on every restart,
   so `ensureRoot` must create the root only when it is missing. Generated
   Rust offers `try_get()`, which returns an `Option`, next to `get()`. This
   avoids needing a per-concept "created" event.
3. **Moving the role is one operation.** It takes the new member, plus that
   subset's own fields if it has any (for example a new `markedAt`).
4. **Stored references are never re-pointed.** If a field typed `a Root
   Folder` still holds the old root after the role moves, the commit fails,
   and the error names that field.
5. **Names.** A top-level singleton subset introduces a new qualifier. It
   cannot reuse a classification value (`an optional Resolved Note` next to
   `a Status is Open, Resolved, or Archived` is an error). It cannot reuse an
   existing subset's qualifier either: one qualifier cannot be both a singleton
   subset and a plural subset of the same set.
6. **A correction to the singleton decision.** Plain singletons cannot be
   cleared, so their existence can fail only at startup. A plain singleton
   subset can also fail at commit during a request, when its member is
   deleted. That is the intended protection.

### Engine side

- Storage: at most one row holding the member's identity, plus any fields
  declared on the singleton subset.
- At commit: a plain singleton subset has its member; "at most one" holds by
  construction; containment sentences and subset-typed fields are checked as
  for any subset.
- Generated Rust: `get()`, `try_get()`, `set(member, fields)`, and `clear()`
  for the optional form only.

### Not covered

A count limit on an ordinary subset ("at most one Open Window"). A `Rule:` line
is enough until a real need appears.

## What to send back

One of: **accept**, **accept with a change** (say which), or **reject** (say
why). Then name any remaining concern you consider serious. Keep it under 200
words.
