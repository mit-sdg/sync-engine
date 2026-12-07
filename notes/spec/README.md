# Specification format

How a concept's specification is written, beyond its state (SSF, in
[../ssf/](../ssf/)).

| File | Decisions in one line |
| --- | --- |
| [01-concept-file.md](01-concept-file.md) | One concept per `.concept` file: header `concept Name [Params]`, then purpose, principle, state, actions, queries in fixed order (queries optional); two-space indentation; `--` comments. |

Not designed yet: the syntax of actions and queries.
- [02-actions-and-queries.md](02-actions-and-queries.md): how actions and queries are written, refusals, and the Rust generated from them.
