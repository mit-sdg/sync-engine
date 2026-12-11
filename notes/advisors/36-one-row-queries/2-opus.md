# Round 36: Opus 5.5

**My verdict: (a). Make the member check *be* the lookup, and hand the query the row it found.** For actions, keep plain identities.

## 1. Which option, and why

With (a), the generated caller writes

```rust
let Some(task) = read.tasks().get(task_id) else { return Err(NotFound { code: "TaskNotFound", .. }) };
```

and the trait becomes

```rust
fn get_task(&self, tx: &ReadTx<'_>, task: TaskView<'_>) -> GetTaskRow;
```

The case that "can't happen" doesn't exist anywhere: not in the implementation, the generator, or the engine. The check and the lookup are now one operation, where today the row is looked up twice. A query can't write, so the view stays valid for the whole call. The view must expose `id()`.

| | Implementer | Generator | Reader |
|---|---|---|---|
| **(a)** | Nothing: the row arrives ready | Moderate: build the view per input. It replaces the existing check. | The Rust signature says what the spec promises |
| **(b)** | Writes `Option` for a query the spec says is exactly one | Small: wrap the answer | The trait contradicts the spec, and `None` reads ambiguously |
| **(c)** | A new `Checked<'tx, Id>` type to learn | A branded lifetime, plus a `row(checked)` on every table | — |

(c) only moves the impossible `None` into the engine. A view can be passed to helpers just as well.

## 2. Actions keep plain identities

An action holds `&mut Tx`, so it can't also hold a borrowed view, and it can remove the member before reading it. So actions keep ids, but make the missing case honest: let the implementation return the generated `<Part>NotFound` refusal itself. That is a real refusal: it can happen after the action has removed the member itself.

## 3. Other kinds of inputs

| Input | What the query receives |
|---|---|
| Several member inputs | One view each, all checked before the call, in parameter order. The first that is missing answers its own `NotFound`. |
| An optional member input | `Option<TaskView<'_>>`. A present id that isn't a member is still `NotFound`; absent stays `None`. |
| A set or seq of members | A slice of views in input order (`&[TaskView<'_>]`). |
| A member of a subset (`Done Task`) | The subset's view, which also gives access to the parent row's fields. |
| A parameter-typed identity (another concept's) | Not checked, so it stays a plain id. A row keyed by it may be absent: that query is honestly `optional`, or its fields are. |

A row that combines the member with other state: `tx` stays available. If the other state may be absent, the spec should say so with an optional output field. References inside the row are guaranteed only at commit, so following a reference stays fallible; if concepts start to need it, add one narrow helper (`tx.users().referenced(id) -> Result<UserView, Dangling>`), turned into a fault by generated code. Wait until a real concept needs it.

## 4. What changes in the spec notes

In `notes/spec/02-actions-and-queries.md`: "Exactly one row. Each member input is checked and handed to the query as its row; a non-member answers `<Part>NotFound` before the query runs." Add: "Exactly one row is right when every output follows from the inputs' rows and required state. Anything that may be missing is an optional field, or the query is `optional`." The Rust section shows `task: TaskView<'_>` and `task.id()`. For actions, say that implementations may refuse with the generated `<Part>NotFound`. In `notes/ssf/introduction.md` §11, Tasking's `get_task` becomes a direct read of the view's fields.
