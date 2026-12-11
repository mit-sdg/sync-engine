# Round 36: GPT-6.2 Astra

**Choose (a).** For a query’s scalar input that names one of the concept’s own members, generate a borrowed view that exposes both the identity and the row fields. The implementation of `getTask` would receive:

```rust
fn get_task(&self, tx: &ReadTx<'_>, task: TaskView<'_>) -> GetTaskRow
```

It can read `task.title()` immediately and use `task.id()` for related lookups. The generated caller obtains the view with one `get` on the same read transaction used for the call. A miss follows the existing missing-member path. This replaces the current `contains` check and the implementer’s second lookup.

The generator takes on one real cost: it must construct these arguments at every generated query entry point, and existing trait implementations must adopt the new argument type. In return, the Rust return type says exactly what the spec says. Option (b) is cheaper to generate but makes every exactly-one implementation return `Some` and introduces an avoidable runtime fault. Option (c) gives the reader another type to understand. A checked ID alone still requires a lookup and must be tied to the right store and read transaction. Once it carries the resolved row, it is effectively the view.

**Keep action inputs as identities.** An action can remove the member or replace its row. A borrowed input view would conflict with the mutable access the action needs. The entry check still establishes membership when the action starts.

**Use the input’s shape independently of the result’s shape.** Resolve several owned scalar inputs in declaration order, preserving the first `<Part>NotFound` diagnostic. For `optional Task`, pass `Option<TaskView<'_>>`: an omitted task reaches the implementation as `None`, while a supplied stale identity follows the existing missing-member path. Preserve the current zero-row behavior for optional- and many-row queries. Concept parameters stay opaque identities because membership in another concept supplies no local row. Keep `ReadTx` available for queries that combine the given member with other state. If a related lookup can legitimately leave the *whole answer* missing, the spec should declare an optional row.

**Keep the SSF spelling.** Add one sentence to the signature note: “An exactly-one query answers one row whenever its implementation is called; a missing owned member input produces `<Part>NotFound` before the call.” Show the borrowed view in the generated-Rust example. That is where the distinction matters to the author.
