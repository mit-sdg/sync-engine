# How the engine runs a flow

In [Accounting](../README.md#accounting), Ari and Bo can trade names
because the engine checks uniqueness at commit. What happens if the
program tries to find a user by name halfway through the swap?

1. Follow [Running the swap](../README.md#running-the-swap) through
   the [complete swap](../README.md#complete-swap).
2. Save a copy of `crates/swap-users/src/main.rs` as
   `crates/swap-users/complete.rs`.

Before each swap experiment, copy `complete.rs` back to `src/main.rs`.
Run `cargo run --quiet` in `crates/swap-users` for every program
except [Mentors](#mentors), which uses a separate project.
[Blocked registration](#blocked-registration) replaces the whole
program with a call to the Blog app.

## What can a flow see?

The swap uses the identities that `add` returned. They distinguish
the users even while both names are `bo`.

```rust
users.set_name(first, Name("bo".into()));
users.set_name(second, Name("ari".into()));
```

An *index* maps a value to the rows that match it. The engine indexes
unique keys. An ordinary value field without a key has no lookup
index of its own. The engine also indexes which sets and subsets
a row belongs to and which rows refer to it, as in
[Mentors](#mentors).

Each setter updates the row and its indexes before it returns. This
table shows which users the name index contains between calls.

| Point in the flow | Rows matching `ari` | Rows matching `bo` |
| --- | --- | --- |
| Before either call | #1 | #2 |
| After the first call | None | #1 and #2 |
| After the second call | #2 | #1 |

### Midway lookup

The code generator supplies a lookup method for each unique key on
a set. For a single field the name takes the form `find_by_<field>`.
Insert this lookup between the two setters in the complete swap.

```rust
        let found = users.find_by_name(&Name("bo".into()));
        println!("Found first user: {}", found == Some(first));
```

With write access, the lookup returns user #1, the lower of the
two identities. Acting on that choice could change the wrong user.
The engine records an `AmbiguousLookup` fault so the flow cannot
commit, even if the second setter restores uniqueness.

```text
Found first user: true
Unique lookup found more than one member (Users: unique name): Users#1: Users#2
ari
bo
```

### Midway query

The read-only lookup returns a user only when exactly one matches.
With two matches it returns `None` and records no fault. See
[unique lookups](reference.md#unique-lookups) for all three cases.

Replace the `let result` statement in the complete swap with this one.
The query borrows the same write flow through `read_tx` between edits.

```rust
    let result = store.flow(20, 0, |flow| {
        state.tx(flow)?.users().set_name(first, Name("bo".into()));
        let read = state.read_tx(flow)?;
        let found = read.users().find_by_name(&Name("bo".into()));
        println!("Lookup: {found:?}");
        state.tx(flow)?.users().set_name(second, Name("ari".into()));
        Ok(())
    });
```

The program prints the lookup result and the committed names.

```text
Lookup: None
Committed
bo
ari
```

A different request cannot see the two matches. The write flow
borrows the store exclusively. Several `Store::read` calls can share
committed state. Each read has its own time and fault record, so a
query that returns an invalid user identity can fault its own request
without affecting another read.

## What gets undone?

To restore both the rows and their indexes after a fault, the engine
keeps an *undo log* for the write flow. Each entry describes how to
reverse a change. On rollback the engine applies the entries in reverse
order. In [Midway lookup](#midway-lookup) it reverses Bo's edit first,
then Ari's. Looking up `ari` finds user #1 again.

### Why rollback leaves gaps in identity numbers

A callback can copy a new `UserId` into a variable outside the closure
before the store checks promises. Reusing that identity after rollback
would let the caller change a different user. Each set that creates
identities has an *origin*, an allocator with its own counter.
Rollback leaves the counter where it is.

### Missing user

A *reservation* allocates an identity before its row exists. This
lets a program use the identity in the row itself. `get` returns
`None` until `fill` supplies the row. An unfilled reservation breaks
the `Required` promise at commit.

1. In the complete swap, replace both setters with this line.

```rust
        let _ = users.reserve();
```

2. Insert this flow before `store.read`. It fills a new reservation
   and prints the identity as a row label using `RowRef` and the set
   name (`Key`).

```rust
    let next = store.flow(30, 0, |flow| {
        let mut tx = state.tx(flow)?;
        let mut users = tx.users();
        let id = users.reserve();
        users.fill(id, User { name: Name("cal".into()) });
        Ok(id)
    })?;
    let key = engine::Key::new("Users");
    println!("Added {}", engine::RowRef::row(key, next.into()));
```

Rollback removes the reservation for #3. The next user gets #4.
The final read still prints only Ari's and Bo's names.

```text
Required state is missing (Users): Users#3
Added Users#4
ari
bo
```

## Why can an unchanged row block a change?

A *reference* stores a member's identity. It can require the member
to belong to a subset of the set. Changing the target can break
that promise even when the row containing the reference stays the same.

### Mentors

This experiment changes the `state` section of
[Accounting](../README.md#accounting) and regenerates its Rust code.

```text
state
  a set of Users with
    a unique Name
    a Status that is Active or Suspended
    an optional mentor Active User
```

Each row represents a member of `Users`. The list of possible
values for `status` is a *classification*. Each value selects a
subset called a *stage*. SSF combines `Active` with `Users` to name
the stage `Active Users`. The `mentor` field can be absent. Its
type, `Active User`, requires any mentor to belong to that stage.

<details>
<summary>Build Mentors from the complete swap</summary>

1. From the workspace root, run
   `cargo new --quiet --vcs none crates/mentors`. It prints nothing on success.
2. Copy `crates/swap-users/complete.rs` to `crates/mentors/src/main.rs`.
3. Create the directory `crates/mentors/concepts`.
4. Save the README's [Accounting file](../README.md#accounting) as
   `crates/mentors/concepts/Accounting.concept`.
5. Replace its `state` section with the one above.
6. In `crates/mentors/Cargo.toml`, add these lines under `[dependencies]`.

```toml
engine = { path = "../engine" }
codegen-tests = { path = "../codegen-tests" }

[build-dependencies]
codegen = { path = "../codegen" }
```

7. Save this build script as `crates/mentors/build.rs`.

```rust
use std::{env, path::Path};

fn main() -> Result<(), String> {
    let out = env::var("OUT_DIR").map_err(|e| e.to_string())?;
    codegen::build(Path::new("concepts"), Path::new(&out))
}
```

8. Replace the first import in `crates/mentors/src/main.rs` with these lines.
   The generated code uses Accounting's existing `Name` type.

```rust
pub use codegen_tests::accounting::values;
use values::Name;
include!(concat!(env!("OUT_DIR"), "/accounting.rs"));
```

9. Replace the two `add` statements in `startup` with these.

```rust
        let first = users.add(User {
            name: Name("ari".into()),
            status: UserStatus::Active,
            mentor: None,
        });
        let second = users.add(User {
            name: Name("bo".into()),
            status: UserStatus::Active,
            mentor: Some(first),
        });
```

</details>

Both users start active. Bo (#2) names Ari (#1) as mentor. Replace
both setters in the swap with this call to suspend Ari.

```rust
        users.set_status(first, UserStatus::Suspended);
```

Run both Mentors experiments with `cargo run --quiet` in `crates/mentors`.

A *reverse index* maps each membership a reference requires to the
rows that refer to it. Bo's reference has two entries, one for Ari
in `Users` and one for Ari in `Active Users`. Neither entry changes
when Ari leaves the stage. The generated lookup `users.by_mentor(first)`
takes Ari's `UserId` and uses this index to find users she mentors.

The picture shows how the engine finds Bo's unchanged row. The dashed
circle marks the membership Ari lost. The highlighted entry points
from that membership to Bo's `mentor` field. The grey entry still
has a target because Ari remains in `Users`.

![Before the flow, #1 ari and #2 bo are both in Active Users, and #2 names #1 as mentor. Inside the flow, after suspending #1 and before the commit check, #1 is in Suspended Users, and #2 and both reverse index entries are unchanged. The lost Active Users membership of #1 leads to the reverse index entry whose referrer is Users.mentor on #2.](images/lost-membership.svg)

At commit the engine checks each row the flow touched. It also checks
memberships the row had before each edit. For each missing membership
it looks for a reference that still points to it. The fault names
the user with the reference first and its target second.

```text
Referenced member is not in its subset (Users.mentor): Users#2: Users#1
ari
bo
```

For a second run, replace the suspension with a deletion.

```rust
        let _ = users.remove(first);
```

Ari now leaves `Users` too. The engine reports the missing set member.

```text
Referenced member is not in its set (Users.mentor): Users#2: Users#1
ari
bo
```

Clearing Bo's mentor with `users.set_mentor(second, None)` in the same
flow lets either change commit. Removing a user also removes that
user's own subset memberships. A [singleton subset](reference.md#singletons)
such as `a Featured User` selects one user. Removing the selected user
requires a replacement by commit.

## Can the request continue after a refusal?

The [Blog app](../../../fixtures/apps/examples/Blog.app) uses Accounting
to register users. In the
[composition language](../../../notes/compositions/02-language.md),
a `request` names an operation and its inputs. This
[registration request](../../../fixtures/compositions/examples/blog/requests.composition)
handles an action refusal with `on DuplicateName`.

```text
request register(name: Accounting.Name)
  user = Accounting.register(name)
    on DuplicateName: user = Accounting.user(name) otherwise RegistrationFailed
  answer (user)
```

The handler looks up the existing user. If the query finds none,
`otherwise RegistrationFailed` makes the request fail with the error
code named there. On either successful path, `answer (user)` returns
the identity if the flow commits.

The [test implementation](../../codegen-tests/src/accounting/mod.rs)
deliberately adds a row even when it finds a duplicate. This tests
whether the app rolls back the action's writes before the handler runs.
On a second registration of `ari`, two rows hold `ari` when the Rust
method returns `DuplicateName`.

A *savepoint* is a position in the undo log. Before calling the
action, the generated wrapper calls `flow.savepoint()` to get a
`Mark` for that position. If the action refuses, the wrapper calls
`flow.undo_to(mark)` to roll back just the action's writes.
The handler now finds only the original user.

Suppose only Ari (#1) has registered. The picture shows why the
next number stays at 3 after rollback. The engine removes
row #2 and its index entry without rewinding the counter.
The handler's query runs only after the undo.

![At the savepoint, Users holds #1 ari and the next number is 2. register("ari") adds #2 ari, logs a row entry and an index entry for #2, and refuses with DuplicateName. Undoing to the mark pops both entries and removes #2, leaving only the mark in the log, but the next number stays 3. After the undo, the handler calls user("ari") and finds #1.](images/refusal-undo.svg)

### Calling the action directly

Return to `crates/swap-users`. Copy `complete.rs` back to `src/main.rs`.

The swap starts with Ari (#1) and Bo (#2). The duplicate registration
of `ari` gets #3. Rolling back that call removes only #3. Bo keeps
#2 and the next user gets #4.

A call through Accounting's `Actions` trait skips the wrapper.
Replace the `let result` statement with this one. The callback
takes its own savepoint and prints the refusal code after undoing
the call. It skips the handler's `user` query.

```rust
    let result = store.flow(20, 0, |flow| {
        use codegen_tests::accounting::{Accounting, Actions};
        let mark = flow.savepoint();
        let user = Accounting.register(&mut state.tx(flow)?, Name("ari".into()));
        if let Err(refusal) = user {
            flow.undo_to(mark);
            println!("{}", refusal.code());
        }
        Ok(())
    });
```

If a callback returns the refusal as `Err`, the store rolls back
the whole flow. You can skip `undo_to` in that case. Here the
callback returns `Ok` after `undo_to`, so the store can commit.

```text
DuplicateName
Committed
ari
bo
```

### Blocked registration

Blog also uses [Categorizing](../../../fixtures/concepts/examples/Categorizing.concept)
under the instance name `Topics`. Its `create` action refuses duplicate
names with `DuplicateName`. At [startup](../../../fixtures/compositions/examples/blog/reactions.composition)
Blog creates a topic named `Featured`.

This [reaction](../../../fixtures/compositions/examples/blog/acceptance/runtime.composition)
runs in the registration flow. `when` matches a successful action
call. `where` selects *cases*, one set of values for each execution
of `then`. Here only the name `blocked` selects a case.

```text
reaction RejectBlockedRegistration
  when Accounting.register(name)
  where name is "blocked"
  then Topics.create("Featured")
```

The request's handler covers only `Accounting.register`. When
`Topics.create` refuses, the engine records an `UnhandledRefusal` fault
and rolls back the registration. The [Blog test](../../codegen-tests/src/blog/tests.rs)
checks that the user is absent.

<details>
<summary>Print the fault with the Blog app from codegen-tests</summary>

Replace `crates/swap-users/src/main.rs` with this program.
`App::start` takes Blog's initial data and concept implementations.
This request needs no secure random bytes, so the example supplies
a source that fails if called. A `Reply::Faulted` contains an ID
that `app.trace` uses to retrieve the fault.

```rust
use codegen_tests::{
    Computing, accounting, blog::*, categorizing, flagging, posting, publishing, sessioning,
};
use engine::{EntropyUnavailable, Fault, Reply};

fn main() -> Result<(), Fault> {
    let initial = Initial {
        sessioning: sessioning::Initial {
            limits: sessioning::Limits {
                session_lifetime: sessioning::values::Duration(100),
            },
        },
    };
    let concepts = Concepts {
        computing: Computing,
        accounting: accounting::Accounting,
        posting: posting::Posting,
        announcements: posting::Posting,
        publishing: publishing::Publishing,
        flagging: flagging::Flagging,
        sessioning: sessioning::Sessioning,
        topics: categorizing::Categorizing,
    };
    let mut app = App::start(
        initial,
        concepts,
        10,
        3,
        |_| Err(EntropyUnavailable),
        Default::default(),
    )?;
    let input = RegisterInput {
        name: accounting::values::Name("blocked".into()),
    };
    if let Reply::Faulted(id) = app.register(11, 3, input)
        && let Some(fault) = app.trace(id)
    {
        println!("{fault}");
    }
    Ok(())
}
```

</details>

The program prints the action, refusal code and reaction name.

```text
Unhandled action refusal (Topics.create): DuplicateName / RejectBlockedRegistration
```

## Which work shares a commit?

All the actions and `when` reactions in one request share a write flow.
A fault in any of them prevents the flow from committing.

The `when` reactions to the same action are *siblings*. The app
evaluates every sibling's `where` before any sibling can change the
state another one reads there. It runs the selected `then` sections
in alphabetical order by reaction name (case-sensitive). A nested
action's `when` reactions finish before the calling reaction continues.

If siblings assign different names to one user, the last assignment
could hide the conflict. In debug builds the engine reports a
`SiblingWrite` fault for conflicting writes by siblings or their
nested reactions. It counts only writes that remain after rollback
to a savepoint.

The table shows the three
[request endings](../../../notes/compositions/02-language.md#5-requests)
with the registration request's `user` and error code. Both forms
that commit must pass the promise checks first.

| Ending | Effect in a write flow |
| --- | --- |
| `answer (user)` | Commit and return the user. |
| `fail RegistrationFailed` | Roll back and return the error. A `when` reaction can also use `fail` to abort the request. |
| `commit error RegistrationFailed` | Commit and return the error, for example to keep a count of failed attempts. |

### Work after commit

An `after` reaction runs in a separate flow. The app queues the
action's bound inputs and outputs before running its `when` reactions.
Rolling back the action's flow also removes the runs it queued.

The HTTP server or your own Rust code can *drain* the queue (process
pending runs in order) with `app.run_after(now, seed)`. Each run
selects cases from the state it sees when its flow starts. The engine
removes the run in the same commit as its writes.

A failed run cannot undo the original request. If the run rolls back,
the engine tries to record the failure in an archive and remove the
run in a separate flow. If the archive flow rolls back, the run stays
pending and draining stops. See
[after outcomes](reference.md#afterqueue-and-afteroutcome).

The picture follows a variant of registration with two `when`
reactions, `A` and `B`, and an `after` reaction `C`. A dashed line
after a step shows it waiting for the work below it. Rollback removes
everything inside the request flow, `C` included.

![In the request flow, register runs and queues the after run C. Then where A and where B both select cases before then A runs. then A waits while a nested action and its when reactions run, finishes, and then B runs; register waits for all of it. At the commit check, rollback removes C with the rest of the flow. Commit keeps C queued, and a later flow runs where C and then C and removes C at its commit.](images/reaction-order.svg)

## When can a caller rely on a commit after a restart?

The README's swap keeps the rows only in memory. To recover the rows
after a restart, an app registers them for storage and opens a file
journal. A *sync* asks the file system to make appended records durable.

With a journal, the engine checks the promises and appends both changed
rows together. After a successful append it discards the undo log.
The default mode, `CommitMode::Immediate`, waits for a sync before
returning success. If sync fails, the store stops. Reopen the journal
in a fresh store. Check which names survived before retrying.

### Visibility and durability

After startup the HTTP server switches to `CommitMode::Grouped` for
[group commit](../../../notes/engine/09-group-commit-and-parallel-reads.md).
Multiple writes can share a sync. The *committed sequence* identifies
the last successful append. The *durable sequence* identifies the
last append the journal has confirmed on sync.

Suppose both sequences are 1 after startup. Appending the swap
advances the committed sequence to 2. A reader can now see `bo`
and `ari`. The server holds the reader's reply until the durable
sequence reaches 2.

The picture puts the writer, the journal, a reader and the reader's
reply on one timeline.

![The committed and durable sequences start at 1, when readers see ari, bo. The writer's swap ends with an append of record 2; committed becomes 2 and the undo log is discarded. A reader then sees bo, ari while durable is still 1, so its reply is held. When the journal's sync confirms record 2, durable becomes 2 and the reply is sent.](images/grouped-commit.svg)

On restart the app installs its instances and opens the journal before
running startup. The engine restores values and counters, rebuilds
indexes and checks promises across the restored state. Recovery can
report several broken promises together without running actions again.

## Maintainer guide

Use this map to find the code that owns a rule and the tests that
exercise it.

| To change | Start here |
| --- | --- |
| Flow lifetime, time, random draws or rollback | [Store and flow](../src/flow.rs), [undo log](../src/savepoint.rs), [transaction tests](../tests/transactions.rs) |
| Identity allocation or row storage | [Origins](../src/identity.rs), [slots](../src/identity/slots.rs), [tables](../src/table.rs), [page tests](../src/table/tests/paged.rs) |
| Membership, lookup or promise checks | [Member updates](../src/members.rs), [indexes](../src/relations.rs), [generated facts](../../codegen/src/facts.rs) |
| Singleton or collection edits | [Required rows](../src/required.rs), [other singletons](../src/single.rs), [collection fields](../src/collection.rs), [sequence order](../src/sequence.rs) |
| Action results and reactions | [Dispatch](../src/dispatch.rs), [application](../src/application.rs), [sibling writes](../src/siblings.rs), [after queue](../src/application/after.rs), [composition tests](../tests/compositions.rs) |
| Fault details and display | [Faults](../src/errors.rs), [row labels](../src/row_ref.rs), [traces](../src/application/traces.rs) |
| Request registry or retries | [Serving](../src/serving.rs), [request keys](../src/application/request_key.rs) |
| Value encoding and decoding | [Wire](../src/wire.rs), [identity names](../src/wire/identities.rs), [wire tests](../tests/wire.rs) |
| Journal commits and recovery | [Storage](../src/persistence/storage.rs), [state builder](../src/persistence/state.rs), [replay](../src/persistence/replay.rs), [schema tests](../tests/persistence_schema.rs) |

### From a setter to the commit checks

A *fact* is information a row contributes to an index, such as a key
value or membership. The [generated Accounting code](../../../fixtures/concepts/examples/Accounting.rs.expected)
passes a function to `Table::new` that records each user's name as
a key value.

`TableTx::assign` edits a clone of the row. `Members::refresh` collects
the new facts for the member and its subsets. `Graph::replace` removes
the previous facts from the indexes and inserts the new ones.

`Touched` records row identities and previous memberships. Rollback
to a savepoint can leave entries there. They cost extra checks, but
`Relations::check` reads the final rows and indexes, so it sees only
the writes that remain.

Within an instance the engine visits member rows before singletons,
in declaration order and then identity order. It checks missing state,
references and keys for each row before checking lost memberships.
Commit stops at the first fault. Recovery uses `Relations::check_all`
to collect faults across the restored rows.

### Storage and order

A table groups rows by origin. It allocates pages of 1,024 slots on
demand and frees empty pages. A table that takes identities from
another set can start with a large number, for example if the table's
first entry is user #50000. For a slot at least a page beyond the
end of the dense range, the engine uses a sparse map.

SSF allows a sequence (`seq`) both as a top-level collection of rows
and as a field in one row. A `seq` field holds a vector, so editing
it replaces the containing row.

A top-level `seq` keeps order separately from its rows.
[Order tags](../src/sequence/tags.rs) leave gaps between members.
A move into a gap changes one tag. Suppose `Users` is a `seq` and
Ari comes just before Bo. When Ari moves, the undo log records Bo's
identity so rollback can put Ari back before Bo. If Ari was last,
rollback returns her to the end. The journal records the move by
identity.

The [store benchmark](../../codegen-tests/examples/store.rs) measures
inserts and lookups through generated methods.
The design notes cover [the store](../../../notes/engine/05-store.md)
and [running compositions](../../../notes/engine/06-running-compositions.md).
