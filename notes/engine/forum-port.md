# Porting commons' forum (second milestone, step 4)

Set by the lead designer on 2026-12-07: once the language and the engine
work, implement commons' forum side only (no course features, no in-class
activities), test it until it behaves as commons does, then compare the two
backends. This note plans that step; details are settled as we go and
recorded here.

## Scope

**Compositions:** every file in commons' `src/compositions/forum/` (18 files;
the forum sweep, `../compositions/drafts/sweep-forum.md`, covers all 178
compositions and helpers), plus the access compositions the forum cannot run
without: sessions and sign-in (`access/auth.ts`: register the initial admin,
log in, log out, who am I, change password), the policy views
(`access/policy.ts`), and the role endpoints the moderation flows need. Not
included: course, tasks, invitations, and in-class features.

**Concepts** (each a `.concept` file translated from commons'
`design/concepts/<Name>.md`, with a Rust implementation ported from
`src/concepts/<name>/`), by how often the forum uses them: Posting,
Conversing, Trashing, Roling, Notifying, Locking, Tagging, Resolving,
Categorizing, Tracking, Subscribing, Linking, Flagging, Profiling, Pinning,
Formatting, Revising, Reacting, Bookmarking, Authenticating, Sessioning,
Mailing (the queue only; delivery is the outside-world piece), and the new
Hosting (the forum as an identity). Concepts are independent, so their ports
can run in parallel.

**Policy views that read Rostering** (whether a user is an active student):
the forum keeps its own behavior without the course; how is decided when the
policy views are ported, and recorded here.

## How we know it behaves as commons does

Commons has golden wire fixtures: request bodies and the answers commons gave,
with placeholders for identities and times (`tests/wire/fixtures/*.json`).
The forum's are `threads`, `moderation`, `notifications-mentions`,
`profiles-userpages`, `reactions-bookmarks`, `revisions-posts`,
`feed-satellites`, and `forum-links-pins-unread-account`. A Rust test replays
each fixture against the new app through in-process requests and compares
every answer field by field (placeholders match consistently). Fixture setup
steps (`register-user`) become test helpers. A fixture step that depends on
something out of scope is listed and explained.

Also: the forum part of `tests/app/forum-identity-presentation.test.ts`, and
the regression cases from the weirdness checks (purge of a reply-less root
post, a self-answered question, an inbox notification whose post is gone).

## The comparison (step 5)

Commons' forum backend next to the new one: lines of composition code,
concept specifications, Rust implementations, and how a few representative
requests and reactions read before and after.

Done: [forum-before-after.md](forum-before-after.md) (2026-12-07).
