# `engine` API reference

A [`Store`](../src/flow.rs) owns the state of an app. The
[swap](../README.md#running-the-swap) installs the generated `State`
for one instance of Accounting before running flows. Each
`Flow` gives the callback access to the store for one transaction.

## `Store` and `Flow`

`Store::new()` returns `Result<Store, Fault>`. A new store starts at
time 0 with no journal (a record of commits). Each store gets a
namespace that distinguishes its identities from those of other stores.
A process can create at most 4,294,967,294 stores. The `u32`
counter starts at 1 and must advance after each allocation. Dropping
a store does not free its namespace. Exhaustion gives
`FaultKind::IdentityExhausted`.

Choose a method by the access the callback `f` needs. Both `now`
(milliseconds) and `seed` (for random draws) are `u64` values.

| Method | Callback argument | Use |
| --- | --- | --- |
| `startup(now, seed, f)` | `&mut Flow<'static>` | Initialize state in a write flow named `startup`. |
| `flow(now, seed, f)` | `&mut Flow<'static>` | Run a write flow named `flow`. |
| `named_flow(name, now, seed, f)` | `&mut Flow<'static>` | Run a write flow with the supplied `&str` name. |
| `read(now, f)` | `&Flow<'_>` | Read committed state with a separate fault record. |

`startup` and `flow` differ only in the name they pass to
`named_flow` for the journal record. Write methods take `&mut self`.
`read` takes `&self` and allows concurrent reads.

The lifetime inside `Flow` applies to the storage. A write transaction
owns its storage (`'static`). A read transaction borrows the
store's storage (`'_`). In both cases the callback borrows the
flow only for the call. Return identities or owned data for later use.

### `Failure<E>`

The callback returns `Result<T, E>`. The store returns
`Result<T, Failure<E>>`. `Refused` carries the callback's error.
`Fault` carries an engine error, including a broken promise (a rule
the state must satisfy at commit).

Apply the first matching row to either kind of flow. The final four
rows apply only to writes.

| Condition | Store result | Effect |
| --- | --- | --- |
| `stopped()` holds a fatal fault | `Err(Failure::Fault(fault))` | Skip the callback. |
| The flow recorded a fault | `Err(Failure::Fault(fault))` | Undo writes. The first fault wins even if the callback returned `Err`. |
| The callback returned `Err(e)` | `Err(Failure::Refused(e))` | Undo writes. Skip promise checks. |
| A read returned `Ok(value)` | `Ok(value)` | Leave committed time unchanged. |
| A promise failed after the callback returned `Ok(value)` | `Err(Failure::Fault(fault))` | Undo writes. Report the first broken promise. |
| The journal failed | `Err(Failure::Fault(fault))` | See [append and sync failures](#append-and-sync-failures). |
| The [commit counter](#commitmode-and-commitsequences) overflowed in grouped mode without a journal | `Err(Failure::Fault(fault))` | Undo writes. Report `IdentityExhausted`. |
| The write completed | `Ok(value)` | Keep the writes and advance committed time to the flow's time. |

`Flow::record_fault(fault)` records a fault without interrupting the
callback. `faulted()` tests for one. `first_fault()` returns a clone
or `None`.

Even with `E = Fault`, returning `Err(fault)` alone gives
`Failure::Refused(fault)`. In the [swap](../README.md#running-the-swap),
`state.tx(flow)?` would record a store mismatch before returning it.
That fault takes precedence and gives `Failure::Fault(fault)`.
The same mismatch through `state.read_tx(flow)?` gives
`Failure::Refused(fault)` if nothing else records a fault.

### Time and random inputs

Committed time never decreases. Neither a read nor a write can see
a time earlier than the last committed write. `Store::read_now(now)`
returns the greater of `now` and `Store::committed_now()`. Both kinds
of flow expose that time through `Flow::now()` as `Time(u64)`.
After Accounting commits startup at time 10, a read with `now = 5`
sees `Time(10)`. A swap rolled back at time 20 leaves committed
time at 10.

`Flow::random()` draws a `u64` from the write flow's SplitMix64 stream.
Each write flow starts from its supplied seed. For secrets use
`Flow::entropy::<N>()`. Pass a secure source to `Store::with_entropy`.
Its type must implement
`FnMut(&mut [u8]) -> Result<(), EntropyUnavailable> + Send + Sync + 'static`.
The source must fill the entire buffer before returning `Ok(())`.

The source signals failure with the unit struct `EntropyUnavailable`.
`Store::new()` supplies a source that always fails. On failure the
flow returns `[0; N]` and records `FaultKind::EntropyUnavailable`.

### `Mark` and rollback

The undo log records how to reverse writes in a flow.
`Flow::savepoint()` returns a `Mark` in that log.
`flow.undo_to(mark)` restores rows, indexes and sequence order to that
point. Undo preserves the first fault, identity counters and the
position in the random stream.

`undo_to` ignores marks from other stores or earlier write flows.
It also ignores marks for writes already undone. For example, save
mark A, edit a row and save mark B. Rolling back to A invalidates B,
even if a later edit brings the log back to the same length.

## Generated state access

In Accounting, `State::new(&mut store)` installs the set `Users`.
`state.tx(flow)` returns a writable `Tx`. `state.read_tx(flow)` returns
a `ReadTx` that sees the current state of that flow, including earlier
writes. Both return `Err(Fault)` with kind `WrongStore` on a store
mismatch. Only `tx` records that fault. See
[how this affects `?`](#failuree).

### `Table<T>` and identities

A `Table<T>` gives access to one row of type `T` per member. `TableOrder::Set`
specifies an unordered set. `TableOrder::Seq` specifies an ordered
sequence (`seq`). With `TableSource::Owned` the table has its own
`Origin`, an allocator for member identities.

A *parameter* names a type the app supplies to a concept. For example,
[Blog](../../../fixtures/apps/examples/Blog.app) binds Posting's
`Author` parameter to `Accounting.User`. If a concept declares a set
for a parameter, `TableSource::Parameter` lets it store rows under
identities the app supplies. `Table::subset` shares identities with
the base set.

An `engine::Ref` is an opaque 16-byte identity containing the store
namespace, origin and number. `Origin::allocate` starts at 1 and returns
`Result<Ref, Fault>`. On a store mismatch or exhausted counter,
`allocate` records and returns a fault. Accounting wraps each identity
in `UserId`. Its `UserView` borrows the row and exposes the identity
and name.

`Table::tx` gives write access through `TableTx`. `Table::read` gives
read access through `TableRead`.

An *unissued identity* is a placeholder with number 0. It identifies
no row. A write targeting it records `MissingMember`. The table
maps Accounting calls to engine operations and results. IDs in the
generated methods have type `UserId`.

| Generated call | Engine operation | Result or recorded fault |
| --- | --- | --- |
| `users.add(row)` | `add` allocates an identity and inserts a row. | New ID. |
| `users.reserve()` | `reserve` allocates an identity without a row. | New ID. An unfilled reservation breaks `Promise::Required` at commit. |
| `users.fill(id, row)` | `fill` supplies the reserved row. | `()`. Records `NoReservation` for an issued ID without a reservation. |
| `users.get(id)` | `get` borrows the row. | `Some(UserView)` or `None` for a missing row or reservation. |
| `users.contains(id)` | `contains` tests for a readable row. | `bool`. |
| `users.set_name(id, name)` | `assign` edits a clone and updates indexes. | `()`. Records `MissingMember` for an absent row. |
| `users.remove(id)` | `remove` deletes the row and its subset memberships. | `true` for a removed row, `false` for an absent row. |
| `users.iter()` | `iter` visits members. | Iterator over IDs in unspecified order. |
| `users.find_by_name(&name)` | `find_parts` searches the index. | `Option<UserId>`. See [unique lookups](#unique-lookups). |

On allocation failure `add` and `reserve` record a fault and return
an unissued identity. Calling either on a parameter or subset table
records `NoReservation`. Use `TableTx::set(id, row)` to insert or
replace a row under a supplied `Ref`. Accounting owns `Users`, so
its generated interface has no `users.set` method.

### Order

A classification lists possible field values. Each value selects
a subset called a stage. Stages of a `seq` follow its order.

To expose accidental dependencies on set order, debug builds shuffle
iteration over sets, their stages and set fields through flow accessors.
The shuffle uses the seed in write flows and `Flow::now()` in shared
reads.

New members join a top-level `seq` at the end.
`TableTx::move_before(id: Ref, before: Ref)` puts `id` immediately
before an existing member and returns `true`. Both identities must
be present. Passing the same present identity twice succeeds without
moving it. A set or a missing member gives `false`.

### Collection fields

A collection field belongs to one row. `FieldRead` borrows the field.
`FieldTx` clones the containing row for an edit. In the *Contacts*
variant, these fields follow `a unique Name` under `Users`.

```text
    a set of Tags
    a seq of Nicknames
    a set of Contacts with
      a Label
      unique label
```

Each contact has a row of its own fields (`UserContact`). A *pair*
combines the contact with that row. The table maps each field to the
engine type the generator uses and the result of editing a present row.

| Field | Engine type | Edits |
| --- | --- | --- |
| `tags` | `Set<values::Tag>` | `FieldTx::add` returns `false` for a duplicate. |
| `nicknames` | `Sequence<values::Nickname>` | `remove` and `move_before` use zero-based positions before the edit. Out-of-range positions give `None` and `false` respectively. |
| `contacts` | `Pairs<values::Contact, UserContact>` | `FieldTx::set` returns `true` for insertion and `false` for replacement. |

### Singletons

A singleton holds at most one row for the concept instance.
A singleton subset selects at most one member of a base set.
In the *Featured user* variant, these declarations follow the `Users`
block directly under `state`.

```text
  a Policy with
    a Limit
  an optional Banner
  a Featured User
  an optional Pinned User
```

`Count` specifies whether a singleton subset requires a selection.
The table maps each declaration to its storage and initial state.

| Declaration | Engine type | Initial state and access |
| --- | --- | --- |
| `Policy` | `Required<Policy>` | A row at installation. `get` borrows it. `set` replaces it. |
| `Banner` | `Single<()>` | Empty. `get` returns `Option<&()>`. `clear` empties the slot. |
| `Featured User` | `SingleSubset<()>`, `Count::Required` | Empty. Select a user by commit. |
| `Pinned User` | `SingleSubset<()>`, `Count::Optional` | Empty. The selection can remain empty. |

The generated `Initial` holds required rows with required scalar
fields. Supply `Initial { policy: Policy { limit } }` as the second
argument to `State::new`. A required row with only optional or
collection fields starts with those fields empty.

`SingleSubset<T>` is an alias for `Single<(Ref, T)>`. The table
compares the engine getters for `single` of type `SingleSubset<()>`
with the generated getter for `Featured User`.

| Call | Return type | Empty selection |
| --- | --- | --- |
| `single.get(flow)` | `Option<&(Ref, ())>` | `None` |
| `single.tx(flow).get()` or `single.read(flow).get()` | `Option<&(Ref, ())>` | `None` |
| `tx.featured_user().get()` | `UserId` | `required_identity()` records `UnsetAtStartup` and returns an unissued identity. |

During startup, check `tx.featured_user().is_set()` before reading the
selection. Use `tx.featured_user().set(first)` to select Ari.

## `Relations`, `Facts` and `Promise`

[`Relations`](../src/relations.rs) holds the indexes for one concept
instance. A *fact* records what a row contributes to an index, such
as its name or its membership in `Users`. Generated code collects
each row's facts in `Facts`. A `Key` names a membership or unique
index. A `KeyPart` holds one typed value in a unique key.

The [generated Accounting module](../../../fixtures/concepts/examples/Accounting.rs.expected)
names its unique index at module scope.

```rust
const USERS_UNIQUE_NAME: engine::Key = engine::Key::new("Users: unique name");
```

The function that collects facts supplies the name for each user.

```rust
facts.unique(USERS_UNIQUE_NAME, &row.name);
```

`Facts::member_of` records a membership. `set_member` and `subset_member`
record references that require a membership. `outside_reference` records
a reference for reverse lookup without a local membership check.
`unique_parts` combines several fields. Generated code skips the key
if an optional part is absent. `Facts::pairs` collects facts for each
element of a [set with fields](#collection-fields). In Contacts,
`unique label` applies within one user. Two users can reuse a label.

### Stored value requirements

Keep stored values unchanged through shared references. Interior
mutability, for example through `Arc<Mutex<_>>`, can bypass both
the indexes and the undo log. Key parts require
`Clone + Eq + Hash + Debug + Send + Sync + 'static`. Equal values must
hash equally.

### Unique lookups

Use the generated `find_by_name` to look up Accounting's name key.
In the [swap](how-it-runs.md#midway-lookup), write access picks #1,
the lower identity. The table compares the two access methods by
the number of matches at the time of the lookup.

| Distinct matches | `TableRead::find_parts` | `TableTx::find_parts` |
| --- | --- | --- |
| None | `None` | `None` |
| One | `Some(id)` | `Some(id)` |
| Two or more | `None` | `Some(id)` for one match and an `AmbiguousLookup` fault |

### Promise faults

`FaultKind::Promise(promise)` identifies a broken promise.
`Fault.declaration` names the declaration. `Fault.members` lists
distinct rows. For references the source precedes the target. For a
duplicate key at commit, the engine lists the row under examination
and a conflicting row.

These examples start with the [Mentors](how-it-runs.md#mentors)
state. Bo (#2) names Ari (#1) as mentor. Both users are active.
The table maps each independent edit to its fault fields.

| `Promise` | Change left at commit | `declaration` | `members` |
| --- | --- | --- | --- |
| `SetMember` | Remove Ari. | `Users.mentor` | `Users#2`, `Users#1` |
| `Required` | Reserve a third identity and leave it unfilled. | `Users` | `Users#3` |
| `SubsetMember` | Suspend Ari. | `Users.mentor` | `Users#2`, `Users#1` |
| `Unique` | Set Ari's name to `bo`. | `Users: unique name` | `Users#1`, `Users#2` |

## `Fault` and `FaultKind`

Use [`Fault.kind`](../src/errors.rs) to identify the problem.
A `RowRef` in `members` identifies a row, singleton or pair. Its
root is the top-level row containing it. For a contact within Ari's
row, `RowRef::id` returns Ari's identity. A singleton root gives `None`.

Two origins can both issue number 1. When distinct identities in
one fault would print alike, `Fault` adds store and origin numbers.
This fault comes from a parameter set with two users named `ari`.

```text
Members share a unique key (Users: unique name): Users#1 (store 1, origin 1): Users#1 (store 1, origin 2)
```

`members` can be empty. The table lists the triggers for fault
kinds other than [broken promises](#promise-faults).

| `FaultKind` | Trigger |
| --- | --- |
| `AmbiguousLookup` | A writable unique lookup finds multiple matches. |
| `WrongStore` | A store check or identity allocation uses a flow from another store. |
| `NoReservation` | A fill lacks a reservation or a non-allocating table receives an allocation request. |
| `MissingMember` | An edit needs an absent member or targets an unissued identity. |
| `IdentityExhausted` | The store exhausts namespaces, origins, identity numbers or the [commit counter](#commitmode-and-commitsequences) for grouped writes without a journal. |
| `EntropyUnavailable` | The supplied entropy source fails. |
| `UnhandledRefusal` | A refusal escapes a reaction without a handler. |
| `Execution` | A composition fails to run, for example when `FromLiteral::from_literal` returns `None` for text in the composition. `Fault::execution` also constructs this kind. |
| `SiblingWrite` | Debug checks find different writes to the same target by sibling reactions. |
| `UnsetAtStartup` | Code reads a required identity before selection. |
| `InvalidOutput` | A generated output check finds a non-member. |
| `InvalidWireAnswer` | A request answer contains an integer outside the [wire range](#wire-values). |
| `PersistenceLoad` | Conversion from `persistence::LoadError` to `Fault`. |
| `Journal` | A journal operation fails, or the engine cannot apply an order edit to a top-level `seq`. The latter uses the same kind even without a journal. |

`Fault.dispatch` holds a `DispatchTrace` for an unhandled refusal.
It records the action, refusal code and reaction path. For a sibling
conflict it identifies the declaration and both reactions.
`Fault::persistence_error()` returns the underlying `LoadError` when
the fault carries one.

## `Call`, `RequestEnd` and `Reply`

`Code` is an alias for `&'static str`. It names a refusal or request
error. Both a request and a `when` reaction can use `fail Code` to
abort the request. See
[request endings](how-it-runs.md#which-work-shares-a-commit).

Generated code uses [`Call<T, R>`](../src/dispatch.rs) for one action
and its reactions. `Done(T)` carries the output. `Refused(R)` carries
the action's own refusal. `Aborted(Code)` propagates a reaction's
`fail`. `Faulted` signals a recorded fault.

The [generated wrappers](../../codegen/src/application/calls.rs)
check input and output identities for sets the concept owns. When
an input member is absent, the action wrapper capitalizes the input
part's name and appends `NotFound`. For example, a missing `category`
in `Topics.add` gives `CategoryNotFound`.

`application::NotFound` represents a failed read. For a missing
input member, the query wrapper returns
`Err(NotFound::Member { call, code })` for one required row,
`Ok(None)` for an optional row or `Ok` with an empty list for many
rows. The wrapper records `InvalidOutput` for an invalid output.

`app.without_reactions(now, seed, run)` calls concepts through these
checks in one flow without triggering reactions. The callback has type
`impl FnOnce(Direct<'_, '_>) -> Result<T, Code>`. The generated `Direct`
gives access to each instance. The app returns `Result<T, Failure<Code>>`.
It takes [action savepoints](how-it-runs.md#can-the-request-continue-after-a-refusal)
and checks promises at commit. The caller must maintain
any relationships that depend on reactions.

`RequestEnd<T, E>` holds the proposed result of `answer` or
`commit error`. Both keep writes if the flow commits. `fail` returns
an error from the callback and rolls back the flow.

`Reply::from_flow(result, record)` takes the store result and a
callback of type `impl FnOnce(Fault) -> TraceId`. The callback records
a fault and returns its identifier. The table maps each flow result
to a reply and shows when `from_flow` calls `record`.

| Flow result | `Reply<T, E>` |
| --- | --- |
| `Ok(RequestEnd::Answer(value))` | `Answered(value)` |
| `Ok(RequestEnd::CommitError(e))` | `CommittedError(e)` |
| `Err(Failure::Refused(e))` | `Failed(e)` |
| `Err(Failure::Fault(fault))` | `Faulted(record(fault))` |

The generated app uses [`application::Traces`](../src/application/traces.rs)
to keep its 256 most recent faults in memory. `record(fault, now, seed)`
returns a `TraceId`. The app records seed 0 for read requests.
`get(id)` returns a clone of the fault or `None` after eviction.
On the clone, `fault.replay()` returns `Some(FaultReplay { id, now, seed })`.

To reproduce a request fault, start a test app in the same pre-request
state. Call the same request with the original input and the recorded
time and seed. `FaultReplay` holds only the ID, time and seed. If the
request draws secure bytes, supply those separately.

### `AfterQueue` and `AfterOutcome`

[`application::AfterQueue<T>`](../src/application/after.rs) holds
pending `after` reactions in a `seq`. `enqueue` accepts the current
write flow and a payload. Draining processes the queue in order,
one flow per run. `drain` reuses its time and seed. `drain_with` asks
for inputs between runs and stops on `None`. Each run uses at least
the [last committed time](#time-and-random-inputs).

A `watermark` is the store's
[committed sequence number](#commitmode-and-commitsequences)
at a point in the run. It counts journal appends or, in grouped mode
without a journal, write flows that commit.

The returned `Vec<AfterOutcome>` lists outcomes in delivery order.
The engine records `Failed` before it tries to archive a failure.
The table lists the fields of each outcome.

| Variant | Fields and timing |
| --- | --- |
| `Done` | `reaction` and `watermark` after the run commits and removes itself. |
| `Failed` | `reaction`, `watermark` from before the attempt, fault `trace`, `now` and `seed`. |
| `Blocked` | `reaction`, run number `run` and `fault`. The store stopped or the engine could not encode or archive the failure. |

For one failed run, check whether `Blocked` follows `Failed`.

| Outcomes for the run | Queue and archive | Draining |
| --- | --- | --- |
| `Failed` alone | A separate flow commits both the archive entry and the removal of the pending run. | Continue. |
| `Failed`, then `Blocked` | If encoding fails or the archive flow rolls back, the run stays pending. | Stop. |

If the store stops during the run or the archive flow,
[recover from the journal](#append-and-sync-failures) to check whether
the removal survived. A sync can fail after the store discards the undo log.

`failed(store)` reads the archive and returns
`Result<Vec<FailedAfter>, Fault>`.
A successful read gives up to 256 records in order, each with the
reaction name, encoded payload, error text, time and seed.

## Wire values

The [`wire` module](../src/wire.rs) converts between Rust types and
values for requests and storage. `Value` represents null, booleans,
`i128` integers, decimals as text, strings, lists and objects. An
object stores an ordered list of name and value pairs.

`WireCx` maps identities to names. Implement `Wire` for each handwritten
value type. `shape()` describes the representation as a `Shape`.
`encode` returns a `Value`. `decode` returns `Result<Self, BadInput>`.
Both conversions take a `&WireCx`.

`wire_fields!` declares a struct with public fields and implements
`Wire`. `Value::field` returns `Ok(None)` for absence,
`Ok(Some(&Value::Null))` for null and `Err(BadInput::DuplicateField(_))`
for a repeated key. Choose a policy by how it handles absence and null.

| Policy | Absent key | Present key with null |
| --- | --- | --- |
| `required` | `MissingField` | Decode null as the field type. |
| `optional` | `None` | `None` |
| `defaulted` | Evaluate the default. | Decode null as the field type. |

`required_set`, `optional_set`, `defaulted_set` and `defaulted_optional_set`
reject repeated decoded elements. `defaulted_optional_set` returns
`None` for null and uses the default only for an absent key.

`wire::json::decode(bytes, remaining)` accepts UTF-8 JSON. Each call
has its own budget of `remaining` values. Each container and each
value inside it costs one. Object keys cost nothing. The decoder
allows 64 levels of arrays and objects. It rejects duplicate object
keys and numbers other than integers in the range
−(2⁵³ − 1) through 2⁵³ − 1. `json::encode` writes decimals as strings.
`json::encode_exact` preserves decimal and large integer variants for
the journal. See the [wire tests](../tests/wire.rs).

### `WireCx` and `Origin`

A fault displays Ari as `Users#1`. The wire form `Accounting.Users~1`
uses a registered origin name and a positive decimal `u64` without
leading zeros.
`wire_identity!` declares the typed wrapper and its `Wire` implementation.

Use `register_origin(name, origin)` for each spelling. The first name
for an origin is canonical. Later names decode as aliases. Names must
be nonempty and exclude whitespace, control characters, `/` and `~`.
Reusing a name for a different origin gives `OriginNameConflict`.

Use `set_kind::<T>` with origins or `set_named_kind::<T>` with registered
names to specify the allowed origins for type `T`. `decode_kind::<T>`
returns `InvalidIdentity` for bad syntax or an unknown origin and
`WrongIdentityKind` for a known origin outside that type. Decoding
does not test allocation or membership. Check membership in the flow.

### Values in compositions

Implement the [capability traits](../src/capabilities.rs) that
[composition expressions](../../../notes/compositions/02-language.md)
use for a handwritten type. The table pairs each expression with
the trait the generated code calls.

| Expression | Trait |
| --- | --- |
| Test a value as true or false in `where` or `if` | `Condition` (`holds() -> bool`) |
| Text or Boolean literal | `FromLiteral` |
| Numeric literal or count | `FromNumber` |
| Current time | `FromClock` |
| Limit or offset | `PageBound` |
| Sum | `Sum` |

## `Served` and `Request<A>`

[`Served`](../src/serving.rs) exposes a generated app to a transport.
`requests()` returns a static slice of requests. In `Request<A>`,
`A` is the app type. Each entry describes the name, address, input
and answer shapes, error codes and codes that can keep writes
(`committed_errors`).

Use `writes()` to decide whether the request needs exclusive access.
Use `reader()` to get the function that runs a read with `&A`. It
returns `None` for a write. With exclusive access,
`run(app, now, seed, input)` takes `&mut A` for either kind and
returns `Reply<Value, Code>`. Only writes use the seed.

### Request keys

A [request key](../../../notes/engine/11-request-keys.md) identifies
a write for retries. `with_request_keys` registers a handler that
takes a `RequestKey` along with the app, time, seed and input.
`takes_request_key()` returns `true` for a write with that handler
if the answer shape contains no `Shape::Credential`, even in nested
fields. For an ineligible request, `run_keyed` returns
`RequestReply::Fresh(Reply::Failed("RequestKeyInvalid"))`.

`application::RequestKey::parse` accepts a decimal issue time in
milliseconds, a dot and 32 to 128 hexadecimal digits in pairs. The
time must use the canonical `u64` spelling and be at most 300,000 ms
ahead of `now`. An issue time older than the supplied retention gives
`RequestKeyExpired`. Invalid syntax or a time too far ahead gives
`RequestKeyInvalid`. Treat the raw key as a secret.

[`application::Requesting`](../src/application/request_key.rs) binds
the key to the request address and input. The generated app decodes
and re-encodes the input before comparison. `RequestKey::fingerprint`
excludes the configured top-level session field, sorts object fields
by name and sorts elements of `Shape::Set` by their exact JSON encoding.
It preserves ordinary list order.

A new commit with a key can remove up to two expired records. The
store remembers the latest issue time among all removed records as
its pruning cutoff.

The table shows how `Requesting` handles a parsed key. `Replayed`
returns a saved result. `Fresh` carries the reply for this attempt,
including errors that prevent execution.

| Condition | `RequestReply` and effect |
| --- | --- |
| Matching key, address and input | `Replayed(RequestEnd<String, String>)` with saved JSON answer text or error code. Skip execution. |
| Existing record with different address or input | `Fresh` with `RequestKeyReused`. |
| No record and issue time at or before the pruning cutoff | `Fresh` with `RequestKeyExpired`. |
| No record and missing required session | `Fresh` with `Unauthorized`. |
| New eligible request | `Fresh` with the flow's reply. |

When a keyed request commits, `Requesting::run` saves its `answer`
or `commit error` in the same flow. For example, the wrapper undoes
a duplicate registration of `ari`. The
[`DuplicateName` handler](how-it-runs.md#can-the-request-continue-after-a-refusal)
finds Ari, so the request can still commit and save her identity as
its answer.

Rolling back the whole request flow leaves no saved outcome. This
happens on `fail` (`Failure::Refused`) or when the encoded answer or
error code exceeds 64 KiB and faults the flow.

## `StartOptions` and persistence

The generated `App::start(initial, concepts, now, seed, entropy, options)`
installs state, opens the journal if supplied and runs startup.
It returns `Result<App, Fault>`. Pass the generated `Initial` for
initial rows and `Concepts` for the Rust implementations. `now` and
`seed` are `u64` values. `entropy` takes the same
[secure source](#time-and-random-inputs) as `Store::with_entropy`.

The final argument, [`application::StartOptions`](../src/application.rs),
defaults to no journal, aliases or migrations. These fields configure
recovery and naming.

| Field | Use |
| --- | --- |
| `journal` | The field type is `Option<Box<dyn Journal>>`. Use `persistence::MemoryJournal` for in-process tests or the [file journal](../../persistence/README.md) for recovery from disk. |
| `aliases` | Supply `Aliases.origins` for former wire names and `Aliases.stored` for renamed stored declarations or fields. |
| `migrations` | Supply a checked `persistence::migration::Migrations` history for [declared migrations](../../../notes/engine/12-migrations.md). |

Each alias pairs `original` with `current`. The app registers matching
original names before the current name through
[`WireCx::register_origin`](#wirecx-and-origin). The first registered
name remains the spelling used for wire output.

### Stored state

The [`persistence` module](../src/persistence.rs) defines the data
exchanged with a `Journal`. The generated `App::schema_description()`
returns a `SchemaDescription` for the app's stored state. Use
`current.compatibility(&stored, aliases)` to check for `SchemaIssue`
values before loading.

`Wire::NORMALIZATION_VERSION` defaults to 1. Increase it when a stored
value type changes how it normalizes values. The compatibility check
reports `ChangedValueNormalization` for a version change on a stored
type.

Implement `Wire` so a stored value survives decoding and re-encoding
with both its Rust value and its encoding unchanged. When collecting
rows for a journal record or snapshot, the engine [checks both](../src/wire.rs).
A failed check gives `LoadError::State`. During a write this rolls
back the flow.

These types distinguish the records a journal accepts from the state
the engine restores.

| Type | Contents |
| --- | --- |
| `Change` | Counter, row, singleton, complete sequence order or order edits. `Row` with `value: None` removes a row. |
| `ChangeSet` | Request name, flow time, journal trace ID and changes for one record. |
| `Snapshot` | All registered state in declaration order, including live identity counters. |
| `Replay` | Schema, optional snapshot, later change sets and recovery metadata. `into_state()` applies the records in order. |
| `LoadedState` | Stored state by block, last sequence and trace, committed time and source information. `Journal::load_state` returns `Ok(None)` for a new store. |

`Store::open_journal` consumes a store with newly installed state and
returns `Result<Store, LoadError>`. Leave registered tables empty
until the journal opens. When restoring existing state, the engine
rejects a populated table with `LoadError::State`. `LoadError::At`
can wrap a load error with a journal location.

Recovery checks promises across restored state. `LoadError::Promises`
can hold multiple faults. If a compatible schema change adds a
[required singleton subset](#singletons) without a migration, the
old state has no selection to restore. The engine defers that promise
until startup commits. Startup must select a member.

### `CommitMode` and `CommitSequences`

`Store::sequences()` returns `CommitSequences`. With a journal,
`committed` is the sequence of the last successful append. `durable`
is the last sequence the journal confirmed on sync. Under an unchanged
schema, a write with no stored changes can finish without an append.

`CommitMode::Immediate` is the default. The store syncs before
returning success. To group writes, pass `CommitMode::Grouped` to
`Store::set_commit_mode`. The caller must then call `store.sync()` to
make pending appends durable. It returns `Result<u64, Fault>` with
the confirmed sequence on success.
See [visibility and durability](how-it-runs.md#visibility-and-durability)
for the interval between a read and its HTTP reply.

Without a journal, `committed` and `durable` report the same counter.
It starts at zero. Each successful grouped write flow increments it
once, even if the flow changes no rows. Reads and immediate writes
leave it unchanged.

`Store::snapshot(wire)` exports registered state. `checkpoint()`
requests a saved snapshot from the journal and can return after the
journal queues the work. With no journal it does nothing. Both operations
require matching committed and durable sequences (`CheckpointPendingSync`).
A new journal or pending schema transition needs its first commit before
a checkpoint (`CheckpointPendingCommit`).

### Append and sync failures

The point of failure determines whether the store can accept another
flow. Inspect `Store::stopped()` or `Served::stopped()` for a fatal
fault. Use `fault.persistence_error()` for its typed cause.

| Failure during a write | Effect |
| --- | --- |
| Collecting stored values gives `LoadError::State` or append gives `JournalError::Encoding` | Undo the flow. The store can run another flow. |
| Other append failure | Undo the flow in memory and stop the store. |
| Sync fails or confirms the wrong sequence | Stop the store. The engine has discarded the undo log. Recover from the journal to determine which commits survived. |

See the [journal format](../../persistence/FORMAT.md) for file records
and [group commit](../../../notes/engine/09-group-commit-and-parallel-reads.md)
for HTTP reply timing.
