# Round 36: a query that answers exactly one row about a member

Answer only, no edits. You may read the repository at
/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon (branch rust-engine). Background:
`notes/spec/02-actions-and-queries.md` (signatures, row shapes, generated `<Part>NotFound`),
`notes/ssf/introduction.md` section 11 (generated Rust and a hand-written Tasking), and the
generator: `crates/codegen/src/application/calls.rs` (the member check before a call) and
`crates/codegen/src/access.rs` (generated table access).

## Where we are

A query's signature says how many rows it answers: `many (...)`, `optional (...)`, or `(...)` for
exactly one. Tasking has

```text
getTask(Task) : (Title, assignee: optional Assignee, dueAt: Time, stage: Stage)
```

and the generated trait method is

```rust
fn get_task(&self, tx: &ReadTx<'_>, task: TaskId) -> GetTaskRow;
```

Before calling it, generated code checks that `task` is one of Tasking's tasks; if not, the
caller gets `TaskNotFound` and the query never runs. Inside, the implementation reads the row with
`tx.tasks().get(task)`, which returns `Option<TaskView>`. The `None` can't happen, but the code has
to handle it, and the guidelines forbid `unwrap`, `expect`, and `panic` outside tests; there is no
value to return either (a `Title` has no default). So the natural one-row query can't be written
cleanly. Actions get the same check (refusing `TaskNotFound`), but an action usually treats a
missing row as a refusal it already has, so the problem is mostly queries'.

## The question

How should a query that answers exactly one row reach the row of a member it was given?

- **(a) Hand it the row:** for each member input, the generated caller looks the row up once and
  passes a view (`task: TaskView<'_>`, or the id and the view). Queries can't write, so the view
  stays valid for the whole call.
- **(b) Let it answer `Option`:** the trait returns `Option<GetTaskRow>` even for exactly-one-row
  queries, and generated code turns `None` into a fault naming the query (an engine or
  implementation bug).
- **(c) A checked identity:** member inputs arrive as a type that proves membership at the call
  (`Checked<TaskId>`), and read access offers an infallible `row(checked)`. Sound for queries, which
  can't change membership; actions would need care.
- **(d) Something else.**

## Please answer

1. Which option, and why? What does each cost the implementer, the generator, and the reader of the
   spec and the Rust?
2. Should actions get the same treatment, or keep plain identities since they can remove members?
3. What about several member inputs, a member input that's optional, and a query whose row combines
   the member with other state?
4. Anything this changes in how the spec or `notes/spec/02-actions-and-queries.md` should describe
   one-row queries.
