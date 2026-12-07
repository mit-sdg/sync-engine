# Task: the `composition` crate, step 3: flow analysis and the flow tree

Decided: `notes/compositions/02-language.md`, section 9 ("How a flow runs"),
and `notes/engine/06-running-compositions.md` (the flow tree as a tracked
snapshot). Read `AGENTS.md` and the crate's README as step 2 left it.

Step 2 gives a checked model of every request, reaction, view, and
computation. This step adds what needs the whole app at once.

## What to build

1. **The trigger graph:** for every action of every instance, the reactions
   it sets off (`when` and `after`), and for every reaction and request, the
   actions it may call (through its steps, its views, and handlers).
2. **Cycles:** a cycle of reactions through `when` or `after` edges is an
   error, with the cycle named in order.
3. **Order warnings** (section 9): a reaction's `then` reads (a lookup in a
   step) a concept that a sibling, or what the sibling sets off, writes; a
   reaction's `where` reads a concept that a sibling writes and its `then`
   acts on that concept; within a body, a step reads a concept written by the
   reactions an earlier step on the same path set off (not the step's own
   call). A warning names the sibling, the write, and the read. "Reads" and
   "writes" are by concept, from the calls each one makes; views written in
   code read all their declared concepts.
4. **Other build hints:** a client identity that reaches another concept's
   action without a membership test on its path; a missing argument that
   skips a `many` call in a declarative section; each condition line that can
   raise a generated `NotFound`.
5. **The flow tree:** for every request, in declaration and name order:
   each reaction and action it can set off, in order, with the selection and
   execution phases shown; the concepts each writes; each refusal that would
   fault; each error code it can answer and where it comes from (including
   generated `NotFound` codes that replace a concept's own); duplicate calls on
   two paths; its `after` runs, apart. Plain, deterministic text. Expose it
   through the crate's entry point so code generation and a command can write
   it.

## Test files

The example app's compositions get a tracked `flow-tree.expected`, checked by
a test (`UPDATE_EXPECTED=1` refreshes it). `compositions/bad/` gains a cycle
and each warning and hint, with snapshots. Tests for the graph's shape.

## Rules

Follow `AGENTS.md`. No new dependencies. Do not commit, push, or edit
`notes/`.

## Done means

`~/.cargo/bin/cargo test --workspace`, `clippy --all-targets -- -D
warnings`, `fmt --check`, `cargo doc --workspace --no-deps` pass with no
warnings.

## Report back

The graph's types, the warnings and hints, a sample of the flow tree, line
counts, and judgment calls.
