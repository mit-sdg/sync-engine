# The Commons forum in Rust

The forum is an end-to-end example of a sync-engine app. It covers threads,
posts, feeds, moderation, notifications, and the access rules these features
use. The app also provides setup, sign-in, sessions, profiles, and roles.
Course workflows, tasks, invitations, and in-class activities are outside its
scope.

## Concepts and compositions

[`Forum.app`](../../example-apps/forum/app/Forum.app) binds 24 concepts.
Hosting owns the forum identity. Roling and Pinning can use the forum or a
conversation as a scope. Posting and Conversing hold posts and their places in
threads. Other concepts hold revisions, links, tags, reactions, and moderation
state. The [concept files](../../example-apps/forum/app/concepts/) declare
state, actions, and queries. Rust implements the generated interfaces.

The [compositions](../../example-apps/forum/app/compositions/) apply policy
and connect those concepts. A signed-in caller can read their own private
profile. Reading another user's private profile requires roster-management
capability. The forum has public threads and feeds and does not bind a
Rostering concept.

The server exposes the forum's HTTP requests under `/api`. Its in-process
drivers use separately listed requests. Timing schedules session expiry.
Session checks treat an expired token as absent even if its expiry action
has yet to run. Sessioning stores token hashes. Mailing queues rendered
notifications and the file provider records deliveries. See the
[forum README](../../example-apps/forum/README.md) for server setup.

## Fixture replay

Eight Commons fixtures cover threads, moderation, notifications and mentions,
profiles, reactions and bookmarks, revisions and posts, feed data, and the
remaining link, pin, unread, and account paths. The Rust harness runs 411
steps, including account setup and direct concept calls. It compares answer
fields, maps identities consistently, and normalizes time placeholders and
error names. The harness compares selected set-valued answers without
regard to order.

The harness checks the fixtures over HTTP and through in-process calls.
Journal replay and sampled restarts compare answers and state with an
uninterrupted run. The harness also checks background snapshots. See
[fixture replay](../../example-apps/forum/tests/wire_replay/mod.rs).

## The comparison

The [pinned source comparison](forum-before-after.md) shows representative
requests, reactions, and views. The [measurements](forum-comparison.md) count
backend lines, compare two feature patches, and report HTTP benchmark results.
