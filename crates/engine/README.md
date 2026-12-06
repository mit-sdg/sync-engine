# engine

`engine` stores generated concept state in memory. One flow can change
several installed concepts; the flow keeps all changes or rolls them back
together. Concept actions read views and write through generated accessors.

Install the generated `State` in a `Store`, run `store.startup(now, seed, …)`,
then run actions with `store.flow(now, seed, …)`. In either closure,
`state.tx(flow)` gives the action its typed access to that concept. A refusal,
fault, or broken promise returns a value rather than panicking.

Run `cargo test -p engine` for transaction tests and
`cargo test -p examples-app` for actions against the generated API.

Design: [The store and transactions](../../notes/engine/05-store.md).
