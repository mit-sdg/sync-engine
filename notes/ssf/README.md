# SSF: the agreed design

These notes record what has been agreed, piece by piece, about concepts and
their state (Simple State Form, SSF) for the Rust sync-engine. Each topic
covers two sides:

- **User side:** what the person writing a concept writes.
- **Engine side:** what the engine does with it.

**Guiding principle:** keep the language minimal, with a few simple
primitives, while making it pleasant to use. Prefer extending a form the
language already has over adding a new keyword. Avoid arbitrary limits.

**About the commons examples:** commons is the largest application built on
sync-engine, but it was built in a hurry and is not a model of good design.
These notes use it only for realistic examples and as evidence of what
applications need, never as a precedent to copy.

**Meanings versus spellings.** The meanings in these files are agreed. Some
spellings are provisional until the specification format is designed, in
particular the concept header (`concept Posting [Author]`).

Start with [introduction.md](introduction.md): SSF in one sitting, six small
concepts, what SSF means as relations (SQL, MongoDB), and the Rust it becomes.

## After the group meeting (decided 2026-12-09)

The group liked dropping primitives and asked for an SSF that does less. The
lead designer decided three changes ([task](../engine/tasks/ssf-simplify.md)):

- **Classifications are spelled `that is`:** `a Stage that is Open, Done, or
  Canceled`. Read aloud, "a set of Flags with ... a Stage is Open" was broken
  English; "a Stage that is Open" is not.
- **No containment sentences.** `a Trusted User is Verified` is gone, and so is
  the promise "containment holds". Nothing in commons used one; a rule like it
  belongs to the actions, or to a `Rule:` line.
- **Classifications only in a top-level block,** so there are no stages inside
  stages. Nothing in commons needed one.

Still open: whether uniqueness that is a policy (one open flag per reporter and
target) stays in the state; when a relationship needs its own identity.

## Topics

| File | Decisions in one line |
| --- | --- |
| [01-concepts.md](01-concepts.md) | A concept is a specification (the source of truth) plus a Rust implementation; the build generates Rust types from the specification. |
| [02-value-types.md](02-value-types.md) | No primitives and no types block. A name that isn't a set, subset, or parameter is a value type; the implementation picks its representation. One name is one type within a concept. Values crossing concepts are matched by representation. |
| [03-names.md](03-names.md) | Member type = set name minus "s", or written out (`Categories (Category)`). No pluralizer, no aliases. The language never inflects user words. Letter case and implicit field names stay. |
| [04-subsets.md](04-subsets.md) | A parameter has an implicit set. Plain subsets may overlap. A subset is one qualifier plus its top-level set. Containment is a sentence (`a Trusted User is Verified`). Subsets are not types in signatures. A warning catches accidental subsets. |
| [05-classifications.md](05-classifications.md) | Enums become classifications: `a Status is Open, Resolved, or Archived`, a field whose values name subsets. Stage fields leave with the stage. `optional` means at most one. Signatures use the type name. |
| [06-singletons.md](06-singletons.md) | `a Terms` is exactly one from the end of startup; `an optional Terms` may be absent. Startup is a flow. Singleton subsets stay (count × kind). `try_get()` only during startup. |
| [07-uniqueness.md](07-uniqueness.md) | Field and line forms, lists, `unique` on a stage, equality from the value type's stored form, absent values don't collide, no whole-collection uniqueness, generated lookups. |
| [08-identities.md](08-identities.md) | Only owned top-level sets or seqs create identities. Identities are opaque, stable, distinct, never reused, never chosen, never credentials. Credentials and external identifiers are values. |
| [09-sequences.md](09-sequences.md) | `seq` means order is state that actions control. A top-level seq holds each member once; a field seq may repeat; a subset may be a seq. Sets have no hidden order. |
| [10-set-field-fields.md](10-set-field-fields.md) | A set field may have its own fields (one value per owner and element). The side that declares a relation decides ownership. |
| [11-collections.md](11-collections.md) | A collection is never optional and never holds another collection. |
| [12-promises.md](12-promises.md) | Five promises checked at every commit: plain sets, required fields, subset-typed fields, containment, uniqueness. No automatic cleanup. |
| [13-rules-and-derived-values.md](13-rules-and-derived-values.md) | `Rule:` lines stay prose. Derived values are queries, not state. |

Still undecided: [../open-questions.md](../open-questions.md).
