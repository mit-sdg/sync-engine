# Open questions

## SSF

See also [topics for discussion](ssf/discussion.md).

- **Starting value in a specification.** Should SSF let a plain singleton
  name its starting value, as in “Window starts Closed”? Rust supplies
  starting values. Classification values already have names in SSF.
- **Top-level fields without a wrapper.** Should a specification allow an
  optional value such as `an optional RetentionDays` at the top level?
  A wrapper groups fields that are set together, and `a X` at the top level
  already declares a singleton.
- **Nested `with` blocks.** How deep should they go? A real concept with a
  deeper structure can show whether a distinct set reads better.
- **Fields on a `seq` field and lists without repeats.** A `seq` can repeat
  a value, so a field on an entry needs a way to address its position.
  Could per-owner uniqueness express an ordered list without repeats?
  An action can enforce the rule, or a set can carry an explicit index.
- **Uniqueness over whole collections.** What should it mean when a key
  contains a collection field? A concrete use can establish what needs to
  compare equal.
- **Count limits on subsets.** Should the state express “at most one Open
  Window”? The actions can enforce the rule. Singleton forms express
  exactly one or at most one for the whole subset.
- **Plurals.** Should spelling rules support other languages? Authors can
  supply the singular explicitly.
- **Names in scripts without letter case.** Type and field names have
  uppercase and lowercase rules. What should those rules mean for names
  written in Chinese, Arabic, and other scripts without case?

## Specification and Rust interface

- **Deployment configuration.** Which singleton values should come from
  deployment configuration, and what should the specification say about them?
- **Classification inputs.** What guidance should authors have for choices
  other than stages? Should the checker warn when a classification input can
  choose a stage whose required fields are absent from the action inputs?
  See [classifications and choices](ssf/discussion.md#classifications-and-choices).
- **Classification spelling on the wire.** The generated codec uses the
  declared name, for example `Upheld`. Should a multi-word name keep that
  spelling or use a convention such as `in_review`?
- **Query rows that mix stages.** How should a query over all grades expose
  a field such as `releasedOn` that belongs to one stage, or a classification
  that only some rows have?
- **A query that answers exactly one row about a member.** Generated code
  checks that the member exists before calling `getTask(Task) : (...)`, but
  the implementation still gets an `Option` from `tasks.get(task)` and has no
  clean way to answer the impossible `None`. Should such a query receive the
  member's row, or answer `Option` with `None` turned into a fault?
- **Query filters with several values.** How should a concept query declare
  a filter for notes whose status is Open or Resolved?

## Compositions and the client protocol

- **Classifications crossing concepts.** When two concepts define
  classifications with the same values, can a reaction pass one to the
  other? How should it map different value sets?
- **Reaction trigger values.** Should a trigger match a particular input
  value such as `direction: Up`? A reaction can test the value in `where`.
  It can join action triggers with `or` when they bind the same locals.
- **App-wide rules and paging.** How should an app express shared request
  checks and page through large view results? See the [roadmap](engine/roadmap.md).
- **Temporary references.** How should an offline client refer to a member
  before the server creates it? Request keys handle retries of a writing
  request. See [identities and the wire](ssf/discussion.md#identities-and-the-wire).

## Engine and operations

- **Changing a pending `after` payload.** Pending and failed runs are
  journaled. An incompatible change to a pending payload, such as renaming a
  field, blocks startup while a stored run uses that shape. Should a
  migration be able to transform the payload?
- **Rolling deploys and startup-owned values.** If overlapping app versions
  share a store, which deployment may write a startup-owned value such as
  Terms? The file journal holds an exclusive lock on the store directory.
- **Parallel writes.** Which workload warrants more than one writer, and
  what concurrency model should it use? The HTTP transport can already run
  eligible reads in parallel. Consider parallel specification reading only
  if measurements show a large gain.
- **Symbolic member names in tests.** Should a test be able to refer to
  members by names in place of wire identities?
