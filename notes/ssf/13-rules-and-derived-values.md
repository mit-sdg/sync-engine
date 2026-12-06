# Rule lines and derived values

`Rule:` lines stay. They are prose, and the engine makes no claim about them.

There is no additional keyword for a formal subset of rules. Commons has 270
`Rule:` lines across 55 specifications, so authors clearly need the prose
form. A separate formal keyword was considered and judged not to add enough
value.

Classifications and containment sentences (see [Classifications](05-classifications.md) and [containment](04-subsets.md)) are not formal rules.
Like a subset declaration, they state how sets relate, so they belong to the
structure of the state. Many either/or `Rule:` lines become classifications,
as Noting's "every note has one working status" and the Grants "exactly one of
user or group" show.

## Derived values are queries, not state

A value computed from other state is not declared in SSF. It is a query:

```text
a set of Learners with
  an Allowance
a set of Uses with
  a Learner
  a Days
  a Status is Applied or Canceled
```

"A learner's remaining balance is the allowance minus the days in applied
uses" is a query over these declarations, not a `remaining` field. Storing it
would create a second copy that actions must keep in step, and that can
disagree with the state it came from.

The cost shows in one case already met: a uniqueness key derived from a
display value (`a Username` and `a unique UsernameKey`). Its action must write
both fields in the same flow. Whether a query can carry a uniqueness
constraint, which would remove that burden, belongs with queries.
