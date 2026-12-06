# Advisory brief 1: singletons

You are one of three advisors on the design of a small state notation. This
session will continue: after this question, you will receive further
questions as follow-ups in this same conversation, each in its own brief file.
Keep this context in mind for them.

Everything you need is in this brief. Do not read any other file, run other
commands, or search. This is analysis only: do not edit, create, or delete any
files, and do not write code. Answer directly in your reply.

---

## Background

### Concept design and the engine

Concept design structures software as independent **concepts**. Each is a
self-contained unit of state and behavior with one purpose, such as
Authenticating, Commenting, Voting, or Grading. A concept never refers to
another concept's state. Concepts are composed by reactions, written in a
separate language.

A new engine, written in Rust, runs applications built this way.

- Each concept has a **specification**: its purpose, a principle (a short
  scenario), its state, its actions, and its queries. The specification is
  the source of truth.
- Action bodies are written in Rust. The engine generates Rust types from the
  specification, so the code cannot disagree with it.
- The engine owns all state. Every request runs as one transaction (a
  "flow"), and the engine checks the state's promises when the flow commits.
  If a promise is broken, the flow rolls back with an error that names the
  declaration. The engine never cleans up automatically to keep a promise;
  the action must do it, or refuse.

### Simple State Form (SSF)

A concept's state is written in Simple State Form, an English-like relational
notation. This is the notation as revised so far. A proposal will go to the
two people who designed SSF.

```text
concept Noting [Learner]

a set of Notes with
  a Learner
  a Body
  a Status is Open, Resolved, or Archived
  an optional Pinned Time

a set of Resolved Notes with
  a resolvedAt Time

a set of Flagged Notes
```

How to read it:

- **Parameters.** `[Learner]` is a type parameter supplied by the application.
  A parameter has an implicit set: every Learner the concept's state mentions.
- **Sets.** `a set of Notes with …` declares a set and its fields. The member
  type is the set name minus "s" (`Notes` → `Note`). Any other plural is
  written explicitly: `a set of People (Person)`. There is no dictionary of
  plurals, so the rule works in any human language. The language never
  inflects the user's own words.
- **Fields.** `a Learner` is a field named `learner` of type `Learner`; the
  name comes from the type. `a resolvedAt Time` names the field explicitly.
  Lowercase words are field names; capitalized words are types or sets.
- **Value types.** A capitalized name that is not a set, a subset, or a
  parameter, such as `Body` or `Time`, is an opaque value type. The Rust
  implementation chooses its representation. There are no built-in
  primitives.
- **`optional`** marks a field that may be absent. Every other field is
  required.
- **Plain subsets.** Two capitalized words make a subset: `Flagged Notes` is a
  subset of `Notes`. Subsets may overlap. A subset is always named by one
  qualifier plus its top-level set; qualifiers never stack.
- **Classifications** replace enumerations. `a Status is Open, Resolved, or
  Archived` is a field with exactly one of those values, a type usable in
  action signatures, and one subset per value (`Open Notes`, `Resolved
  Notes`, `Archived Notes`). `a set of Resolved Notes with a resolvedAt Time`
  adds fields that only resolved notes have. When a note leaves Resolved, its
  `resolvedAt` goes with it. `an optional Status is …` means at most one
  value.
- **Containment.** A top-level sentence `a Trusted User is Verified` says
  every member of `Trusted Users` is also in `Verified Users`.
- **Sequences.** `a seq of Comments` means the members are in an order that
  actions control.
- **Fields on a set field.** `a set of Recipes with` / `a set of Ingredients
  with` / `an Amount` gives one amount per (recipe, ingredient) pair.
- **`unique`.** `a unique Email` means no two members share an email, and
  `unique item and voter` means no two members share both. (This is being
  reviewed separately.)
- **`Rule:` lines** hold prose invariants. Nothing checks them.

### Promises the engine checks at commit

1. **A plain set holds everything of its type.** Every member of that type the
   state mentions must be in the set, with its fields.
2. **Required fields are present.** This includes each classification value
   and the fields of the stage a member is in.
3. **A subset-typed field holds only members of that subset.** For example,
   `a Resolved Note`.
4. **Containment sentences hold.**

### The lead designer's guiding principle

Keep the language minimal, with a few simple primitives, while making it very
pleasant to use. Prefer extending a form the language already has over adding
a keyword. Avoid arbitrary limits.

Examples in these briefs sometimes come from a real application built in a
hurry. Treat them as evidence of what applications need, not as good design
to copy.

---

## Question 1: what does a singleton mean?

### What a singleton is

Most declarations are sets. A **singleton** has only one member. It is used
for concept-wide settings or state, and is written with `a` instead of
`a set of`:

```text
concept Banking [Learner]

a Terms with
  an Allowance
  a PerItemLimit

a set of Grants with
  a Learner
  a Days
```

`Terms` is the one set of late-day terms that applies to everyone. The
current notation says a singleton has **exactly one** member.

### The problem

Two facts collide:

1. Fields are required unless marked `optional`, and the engine checks this
   at every commit.
2. When a concept starts, its state is empty. The engine cannot invent an
   allowance or a limit.

So `a Terms with an Allowance` promises something that cannot be true at the
start. In practice such a singleton is **absent until an action sets it**.
The real application has three singletons, and each has a prose `Rule:` line
saying so: "the terms are absent until they are set".

### Options

| | Option | `a Terms with an Allowance` means |
| --- | --- | --- |
| A | Keep the current meaning | exactly one, always. This cannot hold at the start. |
| B | A singleton always means "at most one" | absent until set, with nothing extra written |
| C | Singletons use `optional`, as fields do | written `an optional Terms with …` when it can be absent. A plain singleton means exactly one, and is allowed only when nothing in it is required, so the engine can create it at startup. |
| D | Add default values to SSF | exactly one, created at startup with something like `allowance 0` |

Examples under option C:

```text
an optional Terms with        ← absent until an action sets it
  an Allowance
  a PerItemLimit

a Blocklist with              ← exists from the start, holding an empty set
  a set of Words

a Settings with               ← exists from the start; each setting may be unset
  an optional RetentionDays
  an optional Banner

a Terms with                  ← error: the engine cannot invent the required allowance
  an Allowance
```

Under any option, a singleton's fields follow the normal rules: they can be
required, optional, classifications, or set fields.

Things to consider:

- consistency with `optional` on fields;
- what a reader assumes when reading a specification;
- what a plain singleton is useful for under each option;
- the cost of each option to the language's size;
- what the generated Rust looks like (for example, whether reading the
  singleton returns an optional value).

---

## What to send back

1. Your recommendation, with reasoning.
2. Risks and failure cases of your recommendation. Be concrete: show a small
   specification where it goes wrong, or reads badly.
3. What you would reject, and why.
4. Any option this brief missed.

Keep the answer under about 700 words. Reply in your response; do not write
files.
