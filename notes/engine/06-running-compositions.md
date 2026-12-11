# Running compositions

Codegen turns a checked app and its compositions into Rust. The generated
app calls the concept implementations directly and gives transports a
registry of requests. [Composition language](../compositions/02-language.md)

## What the build produces

The build script reads the `.concept`, `.app`, and `.composition` files
and writes the concept modules and an includable `app.rs`. Each concept
module supplies the struct named after its concept, such as
`posting::Posting`, implementing the generated `Actions` and `Queries`.
`crate::Computing` implements the generated `Computations` and `CodeViews`.
Each app instance has its own state and call wrappers, so two instances of
one concept can set off different reactions.

`App::start(initial, concepts, now, seed, entropy, options)` installs the
instances and opens the journal when one is supplied in `StartOptions`.
It runs `when started` in a startup flow before returning the app. The
caller supplies the entropy source for secrets. The flow's `random()` uses
its own replayable seed.

The app exposes typed request methods and view methods. A write request
runs a flow with exclusive access to the app. A read-only request uses
shared access. The registry carries the request's address, input and answer
shapes, error codes, and whether the request can write. Common operations
live in the engine, and `wire_fields!` declares a row's or input's wire
fields with its Rust struct.

`cargo run -p codegen -- flow-tree <app dir>` prints the wire origins and
the checked flow tree. The tree shows reaction selection and execution
apart. The forum checks the composition tree against `app/Forum.flow`.
Its snapshot test refreshes that file with `UPDATE_EXPECTED=1`.

## Calling an action

The generated wrapper checks input membership for the action's own sets.
A missing member returns the generated `<Part>NotFound` refusal.
The wrapper takes a savepoint if the implementation can refuse, then calls
it with the instance's `Tx`. A refusal undoes rows and indexes to the
savepoint. Allocated identities stay consumed. A recorded fault takes
precedence over a refusal. The wrapper also checks membership of outputs
from the concept's own sets. An invalid output faults the flow.

A successful call first records its `after` runs, then dispatches its
`when` reactions. Siblings gather owned cases from their `where` sections
before any sibling runs its `then` section. The `then` sections run in
name order, depth first. The checker rejects cycles in the reaction graph
and `each` runs as a loop. Debug builds check for conflicting sibling
writes using the surviving undo-log entries.

An `on Code:` handler catches the action's own refusal. A reaction's
`fail` propagates as an abort. An unhandled action refusal in a reaction
faults the flow, with the action, refusal code, and reaction path in the
trace. At the request boundary, `fail` undoes the flow. Both `answer` and
`commit error` keep the flow's writes and queued `after` runs when the
commit checks pass. A broken promise faults the flow and undoes its writes.

Generated query wrappers also check membership. On a missing input
member, a `: (…)` query returns `NotFound`, an optional query returns
`None`, and a many query returns an empty list. Query outputs from a
concept's own sets must also be members. A view returns an owned result
and can propagate a missing member or an engine fault.

## Calling concepts without reactions

`app.without_reactions(now, seed, |d| …)` runs one flow. Use
`d.<instance>.<action>(…)` and `d.<instance>.<query>(…)` to call concepts
with the generated checks and action savepoints. The closure returns
`Result<T, Code>`. An error it returns or a recorded engine fault rolls
back the flow. Commit checks still run. The caller is responsible for the
cross-concept state that reactions ordinarily maintain. This API is
in-process. Requests in the registry run with reactions.

## `after` runs

The generated `AfterRun` enum holds each reaction's payload. The engine
stores pending runs in a seq, with the reaction name and payload version.
Enqueuing a run commits or rolls back with the flow that records it.

`app.run_after(now, seed)` drains the pending seq in order and returns
`Vec<AfterOutcome>`. Each run selects its cases in a separate flow. A
successful run commits its writes and removes itself in that flow. A run
that fails rolls back its writes. A separate flow removes it from the
pending seq and archives its reaction, payload, error, time, and seed.
The outcome carries a trace id, and the archive retains the 256 most
recent failed runs. If a failure cannot be archived, the run stays
pending and draining stops.

After recovery, any run whose removal did not become durable is still
pending. The HTTP writer drains pending runs at startup and after fresh
writes, before handing off the write's reply. See
[The server and the one writer](07-http-transport.md#the-server-and-the-one-writer).

## Wire

`engine::wire::Value` represents null, booleans, integers, decimals as
text, strings, lists, and objects as ordered pairs. An omitted input key
and a key with `null` are distinct. The `Wire` trait describes the shape
and encodes and decodes values with a `WireCx`. Generated implementations
cover identities, classifications, and request rows.

An identity uses its registered origin name and number, for example
`Posting.Posts~17`. `WireCx` maps those names to process-local origins.
Decoding checks the spelling and allowed origins. Membership is checked
when the identity is used. To preserve an origin's spelling across a
rename, supply its alias at startup. The first registered name is the
canonical spelling, so the alias is registered before the current name.

The generated app checks that shared value type names denote the same
Rust type and that built-in names use their Rust types. Value types
implement `Clone + Eq + Hash + Debug + Wire`, with `Ord` where the
composition orders them.

### Text into identities

A computation with identity inputs or outputs receives `&WireCx`.
The forum uses it to read post links and to spell identities in
notification links. For parsed links, the composition checks current
membership before calling a concept, so a link to a deleted post is
dropped.

## The fixture harness

The forum replays commons' wire fixtures through the registry with a
controlled clock, seed, and entropy. The comparison binds identity
placeholders such as `uuid#1` as it encounters them and checks answer
fields and `<date>` values. Lists at fixture paths marked unordered are
compared as multisets. [Forum fixture replay](../../example-apps/forum/README.md#test)

## Open questions

Measure whether a wire-only build, pruning generated direct calls, or
putting the concept implementations in a separate crate improves app
rebuilds enough to justify the change.
