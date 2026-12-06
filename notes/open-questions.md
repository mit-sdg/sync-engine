# Open questions

## Open SSF questions, with current thinking

These go into the SSF proposal as open questions.

- **A classification's starting value written in the specification.** Today a
  plain singleton's starting value comes from the Rust implementation, so
  "Window starts Closed" is invisible to a reader of the specification.
  Classification values are already SSF words, so stating a starting value
  needs no literal syntax. *Thinking:* worth adding if concept-wide state
  machines turn out to be common; otherwise the implementation's starting
  value is enough. A spelling has not been proposed.
- **Top-level fields without a wrapper,** such as `an optional RetentionDays`
  directly at the top level instead of inside `a Settings with`. *Thinking:*
  lean no. It is the most minimal option, but at the top level `a X` already
  declares a singleton, and wrappers group fields that are set together.
- **How deep `with` blocks may nest.** *Thinking:* no fixed limit in
  principle, since a limit would be arbitrary. Each level is identified by the
  path of owners above it. Deeper structure usually reads better as its own
  set, and the engine stores rows either way, so nesting never buys speed.
  Decide when a real concept needs more than one level.
- **Fields on a seq field.** A `with` block on a `seq` field needs a way for
  actions to point at a position, because a field seq may repeat. *Thinking:*
  postponed until position addressing is designed with actions.
- **A list with no repeats,** such as a quiz's ordered questions. *Thinking:*
  enforced by the actions for now. Once fields on seq fields exist, `unique`
  inside such a block (per owner) could state it.
- **Uniqueness over whole collections.** *Thinking:* dropped for now because
  `unique` on a collection field reads three ways; it may return with one
  precise meaning if a second real use appears.
- **A count limit on an ordinary subset,** such as "at most one Open Window".
  *Thinking:* a `Rule:` line until a real need appears. `a` and `an optional`
  already cover "exactly one" and "at most one" for a whole subset.
- **Plurals for other languages.** *Thinking:* postponed. "Plus s, or write the
  singular" already works in every language; language-specific plural rules
  would only save typing.

## Specification format and the Rust interface

- **Names in scripts without letter case** (Chinese, Arabic, and others): the
  rule that types start uppercase and fields lowercase does not work there.
  Cased scripts are fine. See [spec/01-concept-file.md](spec/01-concept-file.md).
- **How actions and queries are written.** The container is decided
  ([spec/01-concept-file.md](spec/01-concept-file.md)).
- **The Rust interface:** how concept implementations are written.
- **Configuration values.** Some singletons are really deployment
  configuration, closer to a concept parameter than to state. This belongs with
  the specification format and the Rust interface.
- **Guidance for other choices, and the proposed warning** for a
  classification input whose stage needs fields the action does not take
  (see "Classifications in signatures" in [Classifications](ssf/05-classifications.md)).
- **Wire casing of multi-word classification values** (`"inreview"` or
  `"in_review"`).
- **`--` comments inside prose and `Rule:` text** (raised in code review
  round 1, `advisors/09-code-review/`). Today `--` starts a comment anywhere,
  so `Lets authors share drafts -- privately` is silently cut short.
  *Recommendation:* whole-line comments everywhere; end-of-line comments only
  in state, actions, and queries; purpose, principle, and `Rule:` text kept as
  written. Waiting for the lead designer.
- **Fields of a stage whose classification is declared on a subset**
  (code review round 1). `a Timeliness is Late or Punctual` under
  `a set of Released Grades with` makes `Late Grades`, whose members are all
  Released. Today a `Late Grades` block inherits only the top-level set's
  fields, so it can redeclare `releasedAt` and cannot name it in a `unique`
  line. *Recommendation:* the stage also inherits the declaring subset's
  fields, and the schema records that the stage lies inside that subset.
  Waiting for the lead designer.

## Queries

- **Query rows that mix stages:** how a query over all grades returns
  stage-specific fields such as `releasedOn`, and how it reports a nested
  classification that only some rows have. This belongs with queries.
- **Filters with several values,** such as notes whose status is Open or
  Resolved.

## Compositions and the client protocol

- **Identities crossing concepts:** how Posting's `Post` comes to fill
  Commenting's `Target`. This belongs with compositions.
- **What a parameter may be bound to:** only identities from owned sets, or also
  values such as an external identifier.
- **Classifications crossing concepts.** Whether two concepts' classifications
  with the same values are compatible when a reaction passes one into the
  other, and how a reaction maps between different value sets.
- **Reactions that match on a value** (`direction: Up`) or respond to either of
  two actions. This belongs with compositions.
- **Creating members on the client, and retries:** request keys for idempotent
  creation, and client-side temporary references (see [Identities](ssf/08-identities.md)).

## Engine and operations

- **Subset membership layout** in the engine: a column on the parent row, or a
  separate table. An engine choice; it does not change SSF.
- **Schema migrations,** including a required field added to an existing
  singleton or set, and existing duplicates found when a `unique` constraint
  is added or a type's normalization changes.
- **Rolling deploys and deployment-owned singletons.** A known hazard. When
  several processes start during a deploy, each runs its own startup flow, so
  a new process can change Terms under an old one that is still serving, and
  an old process that restarts late can write back the old deployment's
  values. Before overlapping versions are supported, decide which deployment
  may write startup-owned values (for example, one startup commit per deploy).
  Every flow is a serializable transaction, so within one store two startup
  flows running `ensureRoot` conflict, and the second re-runs and finds the
  root. The open question is several processes sharing one store during a
  deploy.
- **Symbolic names for members in tests.**
