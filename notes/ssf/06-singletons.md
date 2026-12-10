# Singletons and singleton subsets

## Singletons

A singleton is a declaration with only one member, used for concept-wide
settings or state. It is written with `a` instead of `a set of`:

```text
concept Banking [Learner]

a Terms with
  an Allowance
  a PerItemLimit

a set of Grants with
  a Learner
  a Days
```

### The problem with "exactly one, always"

Today's SSF says a singleton has exactly one member, always. Two facts
collide:

1. Fields are required unless marked `optional`, and the engine checks this at
   every commit.
2. When a concept starts, its state is empty, and the engine cannot invent an
   allowance.

So "exactly one Terms with an allowance" cannot hold at the start. Writing
`optional` instead is misleading for a value that is missing only before the
application is set up: readers take `optional` to mean "can come and go".

### Meaning

- **`a Terms with …` means exactly one in every committed state.** An empty
  store is never a committed state, because startup is the first commit (see
  "Startup" below).
- **`an optional Terms with …` means absence is a real state** that the
  concept's actions must handle: a value that is not there yet while the
  concept runs, or one that can be removed again.

**Rule of thumb for authors:** is there ever a moment, after startup, when the
concept runs without it? If yes, write `optional`. If no, write a plain
singleton, and supply its first value during startup.

```text
a Terms with                      ← exactly one after startup
  an Allowance
  a PerItemLimit

a Window with                     ← exactly one; the implementation says it starts Closed
  a WindowState                     ← a value type: a singleton has no classification

an optional Final with            ← absent until a policy is marked final; can be undone
  a Policy

a Blocklist with                  ← exactly one; starts with an empty set
  a set of Words
```

A value that a person enters later through the running application, such as
terms that staff type in a week after deployment, is `optional`: the concept
genuinely runs without it until then. A placeholder starting value would be a
fake default.

A singleton's fields follow the normal rules: required, `optional`, set
fields. A classification can't be declared on a singleton (decided 2026-12-09);
use a value type. `unique` on a singleton's own field is an error:
there is nothing to compare.

### How a plain singleton gets its first value

| Source | How |
| --- | --- |
| deployment, through another concept | a startup reaction calls `Banking.setTerms(…)` |
| the concept itself, as its own default | the Rust implementation supplies a starting value |
| nothing needed | every field can be absent or empty (Blocklist), so the engine creates it empty |

An example of a starting value supplied by the implementation:

```rust
impl banking::Initial for Banking {
    fn terms(&self) -> Terms {
        Terms { allowance: Days(0), per_item_limit: Days(5) }
    }
}
```

A starting value written in SSF is rejected: SSF has no literals, because value
types are opaque.

### Startup (engine and compositions)

This part belongs to the engine and the composition language, not to SSF. It
is recorded here because the meaning of a plain singleton depends on it.

1. **Startup is a flow, run on every start** before any request is served. It
   is triggered by a `started` event that reactions respond to. Startup
   reactions follow the normal, deterministic flow order.
2. **`started` means deployment owns the value.** A startup reaction runs on
   every restart, so it overwrites edits made through the application. If the
   deployment source fails, startup rolls back and the server does not open.
3. **Missing singletons are filled per singleton.** At the beginning of each
   startup flow, inside its transaction, every plain singleton that is missing
   gets:
   - its starting value from the implementation, if there is one; otherwise
   - an empty member, if every field can be absent or empty (Blocklist).

   This covers the first install, a singleton added in a new version, and a
   concept newly added to the application. Changing a starting value in code
   does not change stored data.
4. **This fills missing singletons, not missing fields.** If version 2 adds a
   required `a PerItemLimit` to a Terms that is already stored, Terms is not
   missing, so nothing is filled. That is a schema migration, the same problem
   as adding a required field to the members of a set.
5. **Plain singletons cannot be cleared.** Generated Rust offers set and
   replace only. So a plain singleton's *existence* can fail only at startup.
   Promises on its fields, such as a field holding `a Resolved Note`, can
   still break during a request, like any member's.
6. **Tests run the same startup check.** The test harness takes starting values
   up front, with no back door for seeding state directly.
7. **There is no "installed" event.** An earlier draft had one that fired
   once, when the store was empty. It is wrong on every upgrade, because the
   store is no longer empty. Per-singleton starting values cover concept
   defaults, and `try_get()` (below) covers "seed once from deployment, then
   editable".

**Errors:**

```text
Startup rolled back: Banking's Terms is missing.
  Actions that set it: Banking.setTerms.
  Set it from a reaction to "started", or give Terms a starting value.
```

```text
Startup rolled back: Banking's Terms has no perItemLimit.
  This field was added after Terms was stored; add a migration that fills it.
```

A read of a singleton before anything has set it is a fault. Its error names
the reader and the singleton.

**Reading a plain singleton during startup.** Generated Rust offers
`try_get()`, which returns an `Option`, on every plain singleton and plain
singleton subset. It lets startup actions be idempotent, which matters
because startup reactions run on every restart:

```rust
fn set_terms_if_missing(&self, tx: &mut Tx<banking::State>, i: SetTermsIn) -> Result<(), Refusal> {
    if tx.terms().try_get().is_none() {
        tx.terms().set(Terms { allowance: i.allowance, per_item_limit: i.per_item_limit });
    }
    Ok(())
}
```

A startup reaction calling `Banking.setTermsIfMissing(…)` seeds the terms from
deployment once and leaves later edits alone. That is the case the dropped
"installed" event was for.

`try_get()` on a plain form is allowed **only in the startup flow**. Anywhere
else it is a fault, because after startup the value always exists, and
handling a "missing" value that cannot happen brings back the defensive reads
plain singletons are meant to remove. On optional forms, `get()` already
returns an `Option`.

**Generated Rust:**

```rust
tx.terms().get()          // Terms directly: it always exists after startup
tx.terms().set(Terms { allowance: Days(3), per_item_limit: Days(5) })

tx.final_().get()         // Option<Final> for an optional singleton
tx.final_().clear()       // only optional singletons can be cleared
```

### How this was decided

- **Round 1** (`../advisors/03-singletons/1-brief.md`): all three advisors chose
  "use `optional` as fields do" over "exactly one, always", "always at most
  one", and default values in SSF.
- **The lead designer objected** that `optional` misleads for a value missing
  only before setup, and raised the case of a Configuring concept setting the
  value through a reaction. That led to startup as a flow.
- **Round 2** (`../advisors/03-singletons/2-revised-brief.md`): all three found the revised
  design better. They identified the upgrade problem, which led to filling per
  singleton and dropping "installed", and asked for deterministic startup
  order, no clearing of plain singletons, tests through the startup check, and
  clearer errors.
- **Final check** (`../advisors/03-singletons/3-final-brief.md`): all three accepted. Opus
  5.5 narrowed item 5 to existence and asked to define `optional` by the rule
  of thumb; GPT-6.2 Astra restored automatic creation of all-empty singletons;
  Fable 5.2 asked to state that filling covers singletons, not fields.
- Gemini 4 Neon answered round 1 only. Its quota ran out, and Fable 5.2 took
  its place.

## Singleton subsets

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
an optional Featured Recipe    ← a singleton subset: at most one
```

A **singleton subset** is not an extra feature. It is the general rule applied
to a subset, and forbidding it would be the odd exception. Today's SSF already
has the form, and the team kept it on purpose ("an element Root Folder picks
out one folder as the root").

### Why keep it

- **It reads like the domain.** "The root folder" is a property of one folder,
  just as "flagged" is a property of a note. The alternative invents a "Root"
  thing whose only job is to point at a folder.
- **The rest of the language can refer to the role.** A singleton subset is a
  real subset, so containment and subset-typed fields work:

  ```text
  a Root Folder is Shared        ← the root folder must be shared

  a set of Mounts with
    a Root Folder                ← a mount must hold the current root folder
  ```

  With a singleton holding a reference, neither can be written except as a
  `Rule:` line.

### Examples

```text
a set of Folders with
  a Name
  an optional parent Folder

a Root Folder                  ← exactly one folder is the root, from the end of startup

a set of Recipes with
  a Title

an optional Featured Recipe with   ← at most one recipe is featured
  a featuredAt Time                ← a field only the featured recipe has
```

| Step | Action | Featured Recipe |
| --- | --- | --- |
| 0 | the concept starts | none |
| 1 | feature r1 at 10:00 | r1, featuredAt 10:00 |
| 2 | feature r2 at 11:00 | r2, featuredAt 11:00 (r1 is no longer featured) |
| 3 | delete r2 | none |

### Choosing a singleton subset or a singleton with a reference

Both forms stay available. They behave differently when the marked member is
deleted:

| The role… | Write | When the member is deleted |
| --- | --- | --- |
| goes with the member | a singleton subset: `an optional Featured Recipe` | the role disappears with it (step 3 above) |
| should block deleting the member | a singleton holding a reference: `an optional Final with a Policy` | the commit fails unless the flow also clears or moves `Final` |

A course's final grading policy is a case for the second form: a careless
`deletePolicy` should not quietly leave the course with no final policy.

For a **plain** singleton subset, deleting the member fails at commit unless a
successor is marked by the time the flow commits. A later reaction in the same
flow may choose the successor.

```text
deleteFolder removed f1, but f1 was the Root Folder and no folder is the root now
  ("a Root Folder")
```

### Rules

1. **Startup.** A plain singleton subset needs a member from the end of
   startup. It comes from:
   - a starting value from the implementation, which is a new member that the
     engine creates and marks. The starting value supplies the new member's
     required fields and any fields of the singleton subset; or
   - a startup reaction, such as one calling `Folders.ensureRoot()`.

   Either way, everything the role requires, such as `a Root Folder is
   Shared`, must hold when startup commits. Initialization is subject to the
   same promises as any later change.
2. **Idempotent startup actions use `try_get()`** (see "Reading a plain
   singleton during startup" above). `ensureRoot` creates the root only when
   it is missing.
3. **Moving the role is one operation.** It takes the new member, plus the
   singleton subset's own fields if it has any (a new `featuredAt`).
4. **Stored references are never re-pointed.** If a field typed `a Root
   Folder` still holds the old root after the role moves, the commit fails, and
   the error names that field.
5. **Names.** A top-level singleton subset introduces a new qualifier.
   - It cannot reuse a classification value: `an optional Resolved Note` is an
     error next to `a Status that is Open, Resolved, or Archived`.
   - One qualifier cannot be both a singleton subset and a plural subset of the
     same set.
6. **Existence during requests.** A plain singleton cannot be cleared, so its
   existence can fail only at startup. A plain singleton subset can also fail
   at commit during a request, when its member is deleted without a successor.
   That is the intended protection.

### Engine side

- **Storage:** at most one row holding the member's identity, plus any fields
  declared on the singleton subset.
- **At commit:** a plain singleton subset has its member; "at most one" holds by
  construction; containment sentences and subset-typed fields are checked as
  for any subset.
- **Generated Rust:**

  ```rust
  tx.root_folder().get()                               // FolderId: always exists after startup
  tx.root_folder().set(f2)                             // move the role
  tx.featured_recipe().set(r2, FeaturedFields { featured_at: now })
  tx.featured_recipe().get()                           // Option<RecipeId> for an optional one
  tx.featured_recipe().clear()                         // only for optional
  ```

### Not covered

A count limit on an ordinary subset, such as "at most one Open Window" over a
classification's subset. A `Rule:` line is enough until a real need appears.

### How this was decided

- **Brief 2** (`../advisors/04-singleton-subsets/1-brief.md`): all three
  advisors (Opus 5.5, GPT-6.2 Astra, Fable 5.2) recommended keeping singleton
  subsets, with a singleton holding a reference as an ordinary alternative.
  Opus and Fable framed the top level as count × kind.
- **Final check** (`../advisors/04-singleton-subsets/2-final-brief.md`): all three accepted
  with small changes. Astra and Fable: "the same flow", not "the same action".
  Astra: starting values supply the new member's fields, and startup satisfies
  every promise. Opus: limit `try_get()` on plain forms to startup. Fable:
  offer `try_get()` on every plain singleton, as the replacement for the
  dropped "installed" event, and use a featured recipe rather than the final
  policy as the example of a role that goes with its member.
