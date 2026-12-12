# engine

`engine` is the Rust runtime that generated app code calls to read and
change data in memory. An app combines *concepts*, each with its own
data and operations. Each copy of a concept is an *instance* with its
own state. An app can use the same concept twice under different names.

A *request* is an operation the app offers a caller. The engine runs
the work of one request in a *flow*, a transaction that can span
several instances.

## Accounting

This [`.concept` file](../../fixtures/concepts/examples/Accounting.concept)
describes user registration. The
[file format](../../notes/spec/01-concept-file.md) uses
[Simple State Form (SSF)](../../notes/ssf/) for the `state` section.

```text
-- Accounting.concept

concept Accounting

purpose
  Register users under distinct names.

principle
  Ari registers "ari". Looking up "ari" finds her user. Another registration
  under that name is refused.

state
  a set of Users with
    a unique Name

actions
  register(Name) : (User)
    refuses DuplicateName when the name is already registered

queries
  user(Name) : optional (User)
```

`purpose` and `principle` explain the goal and give an example.
The [code generator](../codegen/README.md) uses `state` to build
Rust types and methods for accessing the data.
It turns `actions` and `queries` into traits (`Actions` and `Queries`)
that you implement in Rust.

Each member of the set `Users` has one row. SSF derives the field name
`name` from the value type `Name` by lowercasing the first letter.
`unique` makes `name` a *key*. This declaration creates a *promise*
about the data. When the engine commits a flow (keeps its changes),
no two users may have the same name.

The action `register` adds a user. It can return a *refusal*, an
expected error the action declares. For a name already in use, the
action refuses with `DuplicateName`. The query `user` reads the data
without changing it and returns one user or none.

Before calling `register`, the generated app's wrapper takes a
*savepoint*, a point in the flow it can return to. If `register`
refuses, the wrapper undoes just that call's writes before the app
handles the refusal. A [direct call](docs/how-it-runs.md#calling-the-action-directly)
through the `Actions` trait skips the wrapper. To discard the call's
writes and continue, take a savepoint and undo the writes yourself.

A *fault* means the engine found a broken promise or another error
running the flow. If the uniqueness promise fails, the engine rolls
back the whole flow (undoes its writes).

## Swapping names

Ari and Bo want to trade names. Giving Ari the name `bo` leaves two
users named `bo`. Giving Bo the name `ari` in the same flow restores
uniqueness in time for the commit check, called `Unique` in the picture.

The picture shows what a later read sees after each possible outcome.
The cross marks a failed commit check after one change. The dot marks
a successful check after both. The numbers identify the same users
throughout the swap.

![Before the flow, #1 is ari and #2 is bo. Setting #1 to bo inside the flow leaves two users named bo. Ending the flow there fails the Unique check and rolls back to ari and bo. If the second edit sets #2 to ari, the Unique check passes and the flow commits bo and ari.](docs/images/swap.svg)

## Running the swap

An app can call `codegen::build_app` from its [Cargo build
script](../../example-apps/tasks/build.rs). For this example,
[codegen-tests](../codegen-tests/README.md) supplies Accounting's
generated Rust code. Accounting has no swap action, so the program
calls the generated method that sets the `name` field directly.

The workspace requires Rust 1.100. The parser's stack checks use
`stacker` and `psm`, which need a C compiler.

1. Run `cargo new --quiet --vcs none crates/swap-users` from the
   workspace root.
   The command prints nothing on success. The workspace includes
   `crates/*` automatically.
2. In `crates/swap-users/Cargo.toml`, add these dependencies under
   `[dependencies]`.

```toml
engine = { path = "../engine" }
codegen-tests = { path = "../codegen-tests" }
```

The engine's `Store` owns the rows. Accounting's generated `State`
installs `Users` in the store. For each flow, the store calls a Rust
closure. This callback returns `Result<T, E>`, where `E` is its
error type. Even if the callback returns `Ok`, a write must pass
the commit checks.

The store reports errors as `Failure<E>`. A callback's `Err(e)` gives
`Failure::Refused(e)` unless the flow recorded a fault. A recorded
fault or a broken promise gives `Failure::Fault(fault)`. In this
in-memory example the store rolls back the whole flow on either
failure.

The program calls `startup` to add users at time 10 and `flow` to swap
names at time 20. Both start a write flow and differ only in the name
the store gives it. The first argument is the time in milliseconds.
The second is the seed for random draws, here 0. A test can repeat
both inputs to reproduce a failure. A `read` takes a time and a
callback. In every flow the store uses at least the time of the last
committed write.

`state.tx(flow)` gives write access. `state.read_tx(flow)` gives
read-only access to the flow's current state. The program uses
`read_tx` in a separate `read` to see which names the store kept.

Put this program in `crates/swap-users/src/main.rs`. It stops the swap
after the first change so you can see the rollback.

```rust
use codegen_tests::accounting::{State, User, values::Name};
use engine::{Failure, Fault, Store};

fn main() -> Result<(), Failure<Fault>> {
    let mut store = Store::new().map_err(Failure::Fault)?;
    let state = State::new(&mut store).map_err(Failure::Fault)?;
    let (first, second) = store.startup(10, 0, |flow| {
        let mut tx = state.tx(flow)?;
        let mut users = tx.users();
        let first = users.add(User {
            name: Name("ari".into()),
        });
        let second = users.add(User {
            name: Name("bo".into()),
        });
        Ok((first, second))
    })?;

    let result = store.flow(20, 0, |flow| {
        let mut tx = state.tx(flow)?;
        let mut users = tx.users();
        users.set_name(first, Name("bo".into()));
        Ok(())
    });
    match result {
        Ok(()) => println!("Committed"),
        Err(Failure::Fault(fault)) => println!("{fault}"),
        Err(other) => return Err(other),
    }

    store.read(20, |flow| {
        let read = state.read_tx(flow)?;
        for id in [first, second] {
            if let Some(user) = read.users().get(id) {
                println!("{}", user.name().0);
            }
        }
        Ok(())
    })
}
```

Each `add` takes a `User` row and returns a `UserId` that stays with
the user through name changes. Each `get` that finds a row returns a
`UserView`. Its `name()` borrows a `Name`, a wrapper around a string.
The loop prints in `[first, second]` order. The set itself has no order.

In `Failure<Fault>`, the callback's error type is `Fault`. The
constructors return plain faults, so `map_err` wraps them for `main`.
The swap prints the fault inside `Failure::Fault`. The `Err(other)`
arm propagates `Failure::Refused`.

The difference matters if `state` and `flow` belong to different
stores. `tx` records that fault before returning it, so `?` leads to
`Failure::Fault`. In the final read, `read_tx` only returns the error.
Passing it on with `?` gives `Failure::Refused`. See
[flow results](docs/reference.md#failuree).

Run `cargo run --quiet` in `crates/swap-users`. The first line gives
the fault message, the declaration in parentheses and a colon before
each member that shares the key. The next two lines show the original
names.

```text
Members share a unique key (Users: unique name): Users#1: Users#2
ari
bo
```

### Complete swap

Replace the whole `let result = store.flow(…)` statement with this one.

```rust
    let result = store.flow(20, 0, |flow| {
        let mut tx = state.tx(flow)?;
        let mut users = tx.users();
        users.set_name(first, Name("bo".into()));
        users.set_name(second, Name("ari".into()));
        Ok(())
    });
```

Run `cargo run --quiet` again to see the committed swap.

```text
Committed
bo
ari
```

## Using the engine in an app

The [`.app` file](../../notes/compositions/01-application-file.md)
names the instances. A *composition* connects their operations.
A *reaction* specifies work to do when an action succeeds.
Write requests and reactions in
[`.composition` files](../../notes/compositions/02-language.md).
The app runs a `when` reaction in the action's flow and queues an `after`
reaction for a separate flow after commit.

A *journal* records commits so the app can recover after a restart.
The [persistence crate](../persistence/README.md) supplies a file journal.
The [HTTP server](../transport-http/README.md) waits for the journal to
save commits to disk before releasing replies whose data includes them.
A [request key](docs/reference.md#request-keys) lets a caller retry an
eligible write and receive its saved result.

[How the engine runs a flow](docs/how-it-runs.md) follows the swap and
shows how the app handles a duplicate registration.
The [API reference](docs/reference.md) covers state access, flow results
and the interfaces for serving requests and saving state.

## Development

These workspace commands check the engine and its generated callers.

| Command | Expected result |
| --- | --- |
| `cargo test -p engine` | The [engine tests](tests/) pass, including transaction rollback and promise checks. |
| `cargo test -p codegen-tests` | The [generated interfaces](../codegen-tests/src/) work with the concept implementations. |
| `cargo fmt -p engine --check` | No formatting differences. |
| `cargo clippy -p engine --all-targets` | No warnings. |
| `cargo doc -p engine --no-deps` | Cargo generates `doc/engine/index.html` in the target directory. |
