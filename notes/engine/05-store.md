# The store and transactions

One application flow is one transaction across concept instances. Concept
code uses its own generated transaction view. The store applies writes in
memory and records undo entries for rows, indexes, and sequence edits.
A refusal or an execution fault before commit rolls those entries back.
If the action and its reactions succeed, the store checks the affected
state promises before committing.

The store serializes write flows. A read flow borrows committed state with
its own time and fault record. The HTTP server can run eligible readers in
parallel. [Group commit and parallel reads](09-group-commit-and-parallel-reads.md)
describes how it coordinates readers and the writer.

Actions use `tx.now()` for the flow's time and `tx.random()` for the flow's
seeded random stream. Secure entropy is a separate capability supplied by
the application. Effects that need external input or output run through
drivers. [Effects and drivers](10-effects-and-drivers.md) describes that
boundary.

## Rows and identities

A row is a generated Rust struct when it has fields. Its read view borrows
the row. Setters and collection handles record edits so the store can update
indexes and undo changes. A collection edit clones its containing row.
Handwritten value types are plain data. They must stay unchanged through
shared references so that reads cannot bypass the undo log or invalidate an
index. Stored values implement `Wire` and provide the traits used by their
generated rows and collections. Unique key parts use `Clone + Eq + Hash +
Debug + Send + Sync + 'static`.

An identity is a 16-byte reference with a store namespace, an origin, and a
number allocated by that origin. Each owned set or seq has its own origin
and counter. A rollback leaves the counter advanced because an identity
from the failed flow may have escaped. Persistence identifies origins by
name and restores the counters. [Persistence](08-persistence.md) describes
the stored representation.

Tables store rows by identity in lazily allocated pages of 1,024 slots.
Outside identities are grouped by namespace and origin. Distant or
unindexable numbers use a sparse map, which avoids allocating a large page
directory for a single row. Empty pages are freed. Sets are unordered by
contract. Debug builds shuffle set iteration using the flow's seed.

## Indexes and promises

The store keeps indexes for membership, unique keys, and references.
Generated reverse lookups such as `posts.by_author(author)` use the
reference index. They retrieve matches without scanning the table. Stage
membership is indexed. A stage of a seq follows its base seq's order.
Ordered tables use spaced tags in memory. Sequence edits name the member
being changed and, for a move, its new successor. Persistence records the
edit without writing the entire sequence. [Persistence](08-persistence.md)
also describes sequence edits.

The promise checks cover set and subset references, required state, and
uniqueness. Commit checks touched rows and references into memberships that
may have been removed, so an unchanged row can still prevent a deletion.
Removing a base member removes its own subset memberships and singleton
subset roles. Other rows that reference the deleted member keep their
references and cause a promise fault if those references remain at commit.

A flow can reserve an owned identity and fill its row later. This lets rows
refer to themselves or to each other. An unfilled reservation fails the
required-state check. Required top-level singletons get their first values
at state creation. Required singleton subsets select a member during startup.

A unique key may temporarily have two matches during a flow, such as during
a swap. A write-side lookup records an ambiguity fault and returns one of
the matches. The fault prevents the flow from committing. Allocation
failure also records a fault and returns an unissued identity.
[Actions and queries](../spec/02-actions-and-queries.md) describes how faults
are reported.

## Open question

Would parallel writes improve measured workloads? Optimistic writes would
need to validate reads, including scans and lookups with no match.
