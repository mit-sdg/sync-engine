# Commons compositions, before and after

Real compositions from the Commons application (`~/Dev/commons/src/compositions/`),
quoted exactly as authored in the TypeScript-embedded language, each rewritten in
one candidate text syntax. The point is to judge readability, and to find what the
candidate cannot say. Each example has: what it does, **Before** (exact quote with
file and lines), **After** (candidate syntax), and **Notes** (meaning changes,
guesses, gaps).

Paths in **Before** are relative to `~/Dev/commons/src/compositions/`. Action
refusals and query shapes were taken from `~/Dev/commons/generated/commons.md`.

| # | Example | Shape |
| --- | --- | --- |
| R1 | CreatedPostRefreshesDerivedContent | pure reaction; render and links refresh |
| R2 | TrackReplyUnread | one read; unread refresh |
| R3 | BootstrapAdminOnRegister | two reads; two chained actions; role grant |
| R4 | ReplyNotifiesWatchers | fan-out to watchers; 3+ reads; condition view |
| R5 | EditMentionsNotify | fan-out to mentioned people; two views |
| R6 | NotificationQueuesEmail | mail enqueue; `compute` |
| R7 | OpenedTaskListAdmitsItsMembers | `compute` returning a list; fan-out; grants |
| R8 | PurgeClearsCoreForumState | cascade on `Trashing.purge`; conditional siblings; `no` |
| R9 | DeletedPostClearsSatellites | cascade on `Posting.delete` |
| R10 | PurgedPostClearsResolutions | two branches; `.is.not` on a many-row query |
| R11 | PurgeClearsConversationSubscriptions | three reads; `no` |
| R12 | InvalidSessionIsRejected | the guard on every request; `now`; `no(view)` |
| R13 | PublishedAssignmentAssignsAudienceStudents | `is.among`; branches on a value; fan-out |
| R14 | StaffSeatGrantsCourseStaff | literal in the trigger; role grant |
| R15 | DroppedStaffSeatRevokesCourseStaff | implicit join between two reads |
| R16 | LeftMemberReleasesOpenTasks | `now`; fan-out with a filter |
| Q1 | SetDisplayName | simplest request |
| Q2 | TrashItem | paired allow/deny (`mayModerate` / `mayNotModerate`); not found |
| Q3 | CreateThread | create, then start, passing outputs |
| Q4 | ReplyToThread | not found; lock check; two steps |
| Q5 | GetPost | read-only, answers through a former |
| Q6 | AcceptInvitation | refusals become HTTP errors |
| Q7 | DropSeat | a refusing action as the permission check |
| Q8 | RegisterInitialAdmin | `compute` in a request; `is.among` on a boolean |
| Q9 | DeletePost | the longest endpoint |
| Q10 | Latest (submissions) | self or staff; answering `null` |
| V1 | activeUser | optional view with an output |
| V2 | mayModerate / mayNotModerate | alternatives (`or`) and the negated twin |
| V3 | otherUsersMentionedIn | a view returning many rows |
| F1 | theGradebook | nested `each` twice; `whether`; ordering |
| F2 | theHomeFeedByActivity (+ theThreadStatsOf) | `whether`; nested `each`; spliced former; `count`, first, distinct |
| F3 | theTaskList | `compute`; nested `each`; `count` with a filter; optional |

## How to read the After blocks

The candidate syntax leaves some things open. I used these readings everywhere;
Notes refer to them as (C1), (C2), and so on.

- **(C1) `skip` appears in three places.** After `otherwise` in a reaction it
  stops the reaction. Inside a `for each` body I read it as "go on to the next
  row"; otherwise one excluded row would stop the rest of a fan-out. Under a call
  (`on X: skip`) I read it as "the call did nothing; carry on with the next step",
  the only reading that works in a request.
- **(C2) `on X: fail` in a reaction** I read as "record this reaction as failed",
  not "undo the action that triggered it". The original makes no such
  distinction: a refusal inside a reaction is recorded and that branch stops. I
  wrote `skip` for refusals that can happen in normal use (already done, nothing
  to clear) and `fail` for ones that would mean a bug (the role just ensured is
  missing).
- **(C3) `otherwise` inside a view** is not defined. I wrote `otherwise false` in
  a condition view (the view does not hold) and `otherwise none` in a view with
  outputs (the view has no row; the caller's own `otherwise` decides).
- **(C4) Rows in a `read`.** `each x in Q (...)` gives one row per row of `Q`,
  starting with `Q`'s columns; lines below it add fields. The header's field list
  picks the top-level fields; nested lists have no field list. `check ... otherwise
  skip` inside an `each` drops that row. Renaming a field needs `name = x.field`,
  which is not one of the listed statements.
- **(C5) Triggers.** `when X.a () : (out)`: empty parentheses mean "any inputs";
  `: (part: name)` renames an output, like an argument; a trigger whose outputs
  are not used has no `: (...)`.
- **(C6) Sessions.** Every signed-in request starts with
  `user = activeUser (session) otherwise UNAUTHORIZED`. In Commons that answer
  came from the guard reaction InvalidSessionIsRejected (R12), and the endpoint
  itself had no line for it.
- **(C7) Names and values.** Request names are the full path in camelCase
  (`/trash/trash` becomes `trashTrash`). Error codes are Commons' own (`FORBIDDEN`,
  `NOT_FOUND`). String constants are written out (`FORUM` becomes `"forum"`);
  list constants keep their TypeScript name, since there are no list literals.
  Application computations (`compute(...)`) are written like view calls. `now` is
  one instant for the whole flow, like the original `now(at)` (the read-back calls
  it "the current flow's instant").
- **(C8)** Outputs the original bound only to ignore (`.responds({ message })`)
  are dropped.

---

## Reactions

### R1. CreatedPostRefreshesDerivedContent: a pure reaction (no reads)

When a post is created, render its content and record the links it contains.

**Before**: `forum/posts.ts`, lines 47–52

```ts
export const CreatedPostRefreshesDerivedContent = reaction(({ content, post }) =>
  when(Posting.create({ content }).responds({ post })).then(
    Formatting.setSource({ target: post, source: content }).named("render"),
    Linking.setLinksFrom({ source: post, content }).named("links"),
  ),
);
```

**After**

```text
reaction CreatedPostRefreshesDerivedContent
  when Posting.create (content) : (post)
  Formatting.setSource (target: post, source: content)
  Linking.setLinksFrom (source: post, content)
```

**Notes**: Neither action declares a refusal, so there are no `on` lines. The
original ran the two calls as independent siblings (`.named("render")`,
`.named("links")`); here they run in order. Same result, unless a fault in the
first stops the second, which the syntax does not say.

### R2. TrackReplyUnread: one read, then an action (unread state)

When someone replies, register the reply for unread tracking in its conversation.

**Before**: `forum/threads.ts`, lines 76–80

```ts
export const TrackReplyUnread = reaction(({ item, node, conversation }) =>
  when(Conversing.reply({ item }).responds({ node }))
    .where(Conversing._getConversation({ node }).is({ conversation }))
    .then(Tracking.register({ item, scope: conversation })),
);
```

**After**

```text
reaction TrackReplyUnread
  when Conversing.reply (item) : (node)
  conversation = Conversing.getConversation (node) otherwise skip
  Tracking.register (item, scope: conversation)
    on ITEM_ALREADY_REGISTERED: skip
```

**Notes**: `getConversation` is optional, so the line must say `otherwise skip`,
although a node just created by a reply always has a conversation.
`Tracking.register` declares `ITEM_ALREADY_REGISTERED`; the original stopped
silently on it, which `skip` keeps.

### R3. BootstrapAdminOnRegister: two reads, two chained actions, a role grant

When the very first account registers and nobody can administer yet, make sure
the administrator role exists and grant it to that account.

**Before**: `access/auth.ts`, lines 14–28

```ts
export const BootstrapAdminOnRegister = reaction(({ user, role }) =>
  when(Authenticating.register({}).responds({ user }))
    .where(
      Authenticating._getUserCount({}).is({ count: 1 }),
      Roling._hasCapabilityHolder({ context: FORUM, capability: "administer" }).is({
        present: false,
      }),
    )
    .then(
      Roling.ensureRole({ name: ADMIN_ROLE, capabilities: INITIAL_ADMIN_CAPABILITIES }).responds({
        role,
      }),
    )
    .then(Roling.grant({ user, context: FORUM, role })),
);
```

**After**

```text
reaction BootstrapAdminOnRegister
  when Authenticating.register () : (user)
  userCount = Authenticating.getUserCount ()
  check userCount = 1 otherwise skip
  adminExists = Roling.hasCapabilityHolder (context: "forum", capability: "administer")
  check adminExists = false otherwise skip
  role = Roling.ensureRole (name: "administrator", capabilities: INITIAL_ADMIN_CAPABILITIES)
  Roling.grant (user, context: "forum", role)
    on ROLE_NOT_FOUND: fail
    on GRANT_ALREADY_EXISTS: skip
```

**Notes**: Each `.is({ field: literal })` test on a one-row query becomes two
lines (bind, then `check`), because a query call cannot appear inside a
condition. `INITIAL_ADMIN_CAPABILITIES` is a list constant (C7).
`BootstrapAdminOnLogin` (lines 30–44) is the same body on
`Authenticating.authenticate`; as in the original, it must be written out again
(no "when A or B"; I assume a view cannot call actions).

### R4. ReplyNotifiesWatchers: fan-out to watchers, five reads, a condition view

When someone replies, notify every subscriber of the conversation except the
reply's author, the parent post's author, and anyone mentioned in the reply
(those three get other notifications).

**Before**: `forum/notifications.ts`, lines 94–114, and the view it uses, lines 52–59

```ts
export const ReplyNotifiesWatchers = reaction(
  ({ item, parent, conversation, subscriber, parentItem, at }) =>
    when(Conversing.reply({ item, parent, at }).responds({}))
      .where(
        Conversing._getConversation({ node: parent }).is({ conversation }),
        Subscribing._getSubscribers({ target: conversation }).is({ user: subscriber }),
        Posting._getPost({ post: item }).is.not({ author: subscriber }),
        Conversing._getItem({ node: parent }).is({ item: parentItem }),
        Posting._getPost({ post: parentItem }).is.not({ author: subscriber }),
        isNotMentionedIn({ user: subscriber, post: item }),
      )
      .then(
        Notifying.notify({
          recipient: subscriber,
          kind: "followed_reply",
          subject: item,
          link: item,
          at,
        }),
      ),
);
```

```ts
export const isNotMentionedIn = view(
  "(user) is not mentioned in (post)",
  ({ user, post }, _outputs, { username }) =>
    where(
      Authenticating._getById({ user }).is({ username }),
      Posting._isMentioned({ post, handle: username }).is({ mentioned: false }),
    ),
).holds();
```

**After**

```text
reaction ReplyNotifiesWatchers
  when Conversing.reply (item, parent, at)
  conversation = Conversing.getConversation (node: parent) otherwise skip
  reply = Posting.getPost (post: item) otherwise skip
  parentItem = Conversing.getItem (node: parent) otherwise skip
  parentPost = Posting.getPost (post: parentItem) otherwise skip
  for each subscriber in Subscribing.getSubscribers (target: conversation)
    check subscriber != reply.author otherwise skip
    check subscriber != parentPost.author otherwise skip
    check isNotMentionedIn (user: subscriber, post: item) otherwise skip
    Notifying.notify (recipient: subscriber, kind: "followed_reply", subject: item, link: item, at)

view isNotMentionedIn (user, post)
  account = Authenticating.getById (user) otherwise false
  mentioned = Posting.isMentioned (post, handle: account.username)
  check mentioned = false otherwise false
```

**Notes**: The reads that do not depend on the subscriber moved above the loop;
the original listed all six conditions in one `where`, with the fan-out in the
middle. Inside the loop, `otherwise skip` must mean "next subscriber" (C1); if it
meant "stop the reaction", the first excluded subscriber would silence everyone
after them. `Notifying.notify` declares no refusals.

### R5. EditMentionsNotify: fan-out to mentioned people, two views

When a post is edited, notify each user it mentions (other than its author) who
has no notification about this post yet.

**Before**: `forum/notifications.ts`, lines 148–163, and one view it uses, lines
60–64 (the other, `otherUsersMentionedIn`, is V3)

```ts
export const EditMentionsNotify = reaction(({ post, mentioned, at }) =>
  when(Posting.edit({ at }).responds({ post }))
    .where(
      otherUsersMentionedIn({ post }).is({ user: mentioned }),
      isNotYetNotifiedAbout({ user: mentioned, subject: post }),
    )
    .then(
      Notifying.notify({
        recipient: mentioned,
        kind: "mention",
        subject: post,
        link: post,
        at,
      }),
    ),
);
```

```ts
export const isNotYetNotifiedAbout = view(
  "(user) is not yet notified about (subject)",
  ({ user, subject }, _outputs, _bindings) =>
    where(Notifying._hasFor({ user, subject }).is({ notified: false })),
).holds();
```

**After**

```text
reaction EditMentionsNotify
  when Posting.edit (at) : (post)
  for each mentioned in otherUsersMentionedIn (post)
    check isNotYetNotifiedAbout (user: mentioned, subject: post) otherwise skip
    Notifying.notify (recipient: mentioned, kind: "mention", subject: post, link: post, at)

view isNotYetNotifiedAbout (user, subject)
  notified = Notifying.hasFor (user, subject)
  check notified = false otherwise false
```

**Notes**: `for each ... in otherUsersMentionedIn (post)` loops over a view that
returns many rows. The candidate syntax has `for each` only over a concept query,
and no view that returns many rows (see V3). Inlining the view instead costs
four lines here and in the two other reactions that use it.

### R6. NotificationQueuesEmail: mail enqueue, `compute`

Every new notification is rendered as an email and queued to the recipient's
address.

**Before**: `forum/notifications.ts`, lines 32–50

```ts
export const NotificationQueuesEmail = reaction(
  ({ notification, recipient, kind, email, at, text, html, message }) =>
    when(Notifying.notify({ recipient, kind, at }).responds({ notification }))
      .where(
        Authenticating._getById({ user: recipient }).is({ email }),
        compute(computations.notificationMailText, { notification }, text),
        compute(computations.notificationMailHtml, { notification }, html),
      )
      .then(
        Mailing.enqueue({
          key: notification,
          recipient: email,
          subject: "New Commons notification",
          text,
          html,
          at,
        }).responds({ message }),
      ),
);
```

**After**

```text
reaction NotificationQueuesEmail
  when Notifying.notify (recipient, at) : (notification)
  account = Authenticating.getById (user: recipient) otherwise skip
  text = notificationMailText (notification)        -- application computation
  html = notificationMailHtml (notification)        -- application computation
  Mailing.enqueue (key: notification, recipient: account.email,
                   subject: "New Commons notification", text, html, at)
    on MAIL_RECIPIENT_INVALID: skip
```

**Notes**: There is no form for application computations; I wrote them like view
calls (C7). I dropped the unused `kind` in the trigger and the unused `message`
output (C8). `skip`, not `fail`, for a bad address: notifications.md says a queue
refusal must not retract the stored notification, which `fail` would do if it
undid the trigger (C2). Readability snag: the trigger's `recipient` is a user,
while `enqueue`'s part `recipient` takes an email address. I also wrapped one
long call over two lines; the syntax does not say whether that is allowed.

### R7. OpenedTaskListAdmitsItsMembers: a computed list, fan-out, grants

When a task list is opened, decode its member set from its name and grant
membership to every member who has a profile.

**Before**: `tasks/lists.ts`, lines 76–84

```ts
export const OpenedTaskListAdmitsItsMembers = reaction(({ key, list, roster, member, role }) =>
  when(TaskLists.ensureCategory({ name: key }).responds({ category: list }))
    .where(
      compute(computations.taskListMembers, { key }, roster),
      Profiling._getProfilesOf({ users: roster }).is({ user: member }),
      TaskListMembership._getRoleByName({ name: TASK_LIST_MEMBER_ROLE }).is({ role }),
    )
    .then(TaskListMembership.ensureGrant({ user: member, context: list, role })),
);
```

**After**

```text
reaction OpenedTaskListAdmitsItsMembers
  when TaskLists.ensureCategory (name: key) : (category: list)
  roster = taskListMembers (key)                    -- application computation; a list of users
  role = TaskListMembership.getRoleByName (name: "task-list-member") otherwise skip
  for each profile in Profiling.getProfilesOf (users: roster)
    TaskListMembership.ensureGrant (user: profile.user, context: list, role)
      on ROLE_NOT_FOUND: fail
```

**Notes**: `: (category: list)` renames an output (C5, a guess). The role lookup
moved out of the loop; the original read it once per profile, with the same
result. `ExtendedTaskListAdmitsItsMembers` (lines 86–94) is this body again on
`TaskLists.renameCategory`.

### R8. PurgeClearsCoreForumState: cascade on `Trashing.purge`, with conditional siblings

When a moderator permanently purges a trashed item, delete the post and clear its
rendering, links, flags, locks, and unread tracking; if it was the root, unlock
its conversation; if the post record is already gone, remove its leaf node.

**Before**: `forum/purge.ts`, lines 7–36

```ts
export const PurgeClearsCoreForumState = reaction(({ item, node, conversation }) =>
  when(Trashing.purge({ item }).responds()).then(
    where(Posting._getPost({ post: item }))
      .then(Posting.delete({ post: item }))
      .named("post"),
    Formatting.clear({ target: item }).named("formatting"),
    Linking.clearLinks({ source: item }).named("links"),
    Linking.clearBacklinks({ target: item }).named("backlinks"),
    Flagging.clearTarget({ target: item }).named("flags"),
    where(Locking._isLocked({ target: item }).is({ locked: true }))
      .then(Locking.unlock({ target: item }))
      .named("item-lock"),
    where(
      Conversing._getNodeByItem({ item }).is({ node }),
      no(Conversing._parentOf({ node })),
      Conversing._getConversation({ node }).is({ conversation }),
      Locking._isLocked({ target: conversation }).is({ locked: true }),
    )
      .then(Locking.unlock({ target: conversation }))
      .named("conversation-lock"),
    Tracking.unregister({ item }).named("tracking"),
    where(
      no(Posting._getPost({ post: item })),
      Conversing._getNodeByItem({ item }).is({ node }),
      Conversing._hasChildren({ node }).is({ present: false }),
    )
      .then(Conversing.remove({ node }))
      .named("leaf-node"),
  ),
);
```

**After**

```text
reaction PurgeClearsCoreForumState
  when Trashing.purge (item)
  Formatting.clear (target: item)
  Linking.clearLinks (source: item)
  Linking.clearBacklinks (target: item)
  Flagging.clearTarget (target: item)
  Tracking.unregister (item)
  Locking.unlock (target: item)
    on TARGET_NOT_LOCKED: skip                  -- was: only when the item is locked
  Posting.delete (post: item)
    on POST_NOT_FOUND: skip                     -- was: only when the post exists

reaction PurgeUnlocksRootConversation
  when Trashing.purge (item)
  node = Conversing.getNodeByItem (item) otherwise skip
  check no Conversing.parentOf (node) otherwise skip      -- only the root post
  conversation = Conversing.getConversation (node) otherwise skip
  locked = Locking.isLocked (target: conversation)
  check locked = true otherwise skip
  Locking.unlock (target: conversation)
    on TARGET_NOT_LOCKED: skip

reaction PurgeRemovesLeafNodeOfMissingPost
  when Trashing.purge (item)
  check no Posting.getPost (post: item) otherwise skip
  node = Conversing.getNodeByItem (item) otherwise skip
  hasChildren = Conversing.hasChildren (node)
  check hasChildren = false otherwise skip
  Conversing.remove (node)
    on NODE_NOT_FOUND: skip
    on NODE_HAS_CHILDREN: skip
```

**Notes**: The hardest reaction to rewrite. The original is one reaction with
nine independent branches, four with their own conditions. The candidate has no
conditional block inside a body, and `check ... otherwise skip` ends the whole
reaction, so a conditional branch cannot sit in the middle of the list. I used
two ways out: (a) drop the condition and absorb the refusal (`Locking.unlock ...
on TARGET_NOT_LOCKED: skip`), which only works if `on X: skip` means "carry on"
(C1); under the other reading, the first reaction stops at its first refusal and
must split further; (b) move the branch to its own reaction, so one reaction
became three. Meaning risk in (b): the leaf-node reaction must see the state
*before* the first reaction's `Posting.delete` (purge.md: "If Posting is already
absent, it asks Conversing to remove a leaf node; otherwise successful Posting
deletion delegates that request to ordinary post cleanup"). The syntax does not
say in what order several reactions to one action run. If this one runs second,
it also removes the node that R9 removes; `NODE_NOT_FOUND: skip` makes that
harmless, but the work is done twice.

### R9. DeletedPostClearsSatellites: cascade on `Posting.delete`

When a post is deleted, clear what eight other concepts hold about it, and remove
its conversation node if it has no replies.

**Before**: `forum/posts.ts`, lines 61–78

```ts
export const DeletedPostClearsSatellites = reaction(({ post, node }) =>
  when(Posting.delete({}).responds({ post })).then(
    Formatting.clear({ target: post }).named("formatting"),
    Reacting.clearTarget({ target: post }).named("reactions"),
    Pinning.clearItem({ item: post }).named("pins"),
    Bookmarking.clearItem({ item: post }).named("bookmarks"),
    Tagging.clearTarget({ target: post }).named("tags"),
    Tracking.unregister({ item: post }).named("tracking"),
    Linking.clearLinks({ source: post }).named("links"),
    Linking.clearBacklinks({ target: post }).named("backlinks"),
    where(
      Conversing._getNodeByItem({ item: post }).is({ node }),
      Conversing._hasChildren({ node }).is({ present: false }),
    )
      .then(Conversing.remove({ node }))
      .named("leaf-node"),
  ),
);
```

**After**

```text
reaction DeletedPostClearsSatellites
  when Posting.delete (post)
  Formatting.clear (target: post)
  Reacting.clearTarget (target: post)
  Pinning.clearItem (item: post)
  Bookmarking.clearItem (item: post)
  Tagging.clearTarget (target: post)
  Tracking.unregister (item: post)
  Linking.clearLinks (source: post)
  Linking.clearBacklinks (target: post)
  node = Conversing.getNodeByItem (item: post) otherwise skip
  hasChildren = Conversing.hasChildren (node)
  check hasChildren = false otherwise skip
  Conversing.remove (node)
    on NODE_NOT_FOUND: skip
    on NODE_HAS_CHILDREN: skip
```

**Notes**: This reads well only because the one conditional branch (`leaf-node`)
happens to be last, so its `otherwise skip` cuts nothing else off. The eight
clears declare no refusals. The original took `post` as the delete's output; I
wrote it as the input, which is the same value.

### R10. PurgedPostClearsResolutions: two branches; `.is.not` on a many-row query

When a post is purged, clear its accepted answer if it was a question, and clear
the resolution of every other question it answered.

**Before**: `forum/resolutions.ts`, lines 23–34

```ts
export const PurgedPostClearsResolutions = reaction(({ item, question }) =>
  when(Trashing.purge({}).responds({ item })).then(
    where(Resolving._getResolution({ question: item }))
      .then(Resolving.clear({ question: item }))
      .named("question"),
    where(
      Resolving._getQuestionsAnswered({ answer: item }).is({ question }).is.not({ question: item }),
    )
      .then(Resolving.clear({ question }))
      .named("answer"),
  ),
);
```

**After**

```text
reaction PurgedPostClearsResolutions
  when Trashing.purge (item)
  Resolving.clear (question: item)
    on RESOLUTION_NOT_FOUND: skip               -- was: only when item has a resolution
  for each question in Resolving.getQuestionsAnswered (answer: item)
    check question != item otherwise skip
    Resolving.clear (question)
      on RESOLUTION_NOT_FOUND: skip
```

**Notes**: Same move as R8 (a): the first branch's condition became an absorbed
refusal so that the second branch still runs (C1). The chained
`.is({ question }).is.not({ question: item })` becomes `check question != item`,
which is clearer.

### R11. PurgeClearsConversationSubscriptions: three reads; `no`

When a root post is purged, remove every subscription to its conversation.

**Before**: `forum/subscriptions.ts`, lines 59–67

```ts
export const PurgeClearsConversationSubscriptions = reaction(({ item, node, conversation }) =>
  when(Trashing.purge({}).responds({ item }))
    .where(
      Conversing._getNodeByItem({ item }).is({ node }),
      no(Conversing._parentOf({ node })),
      Conversing._getConversation({ node }).is({ conversation }),
    )
    .then(Subscribing.clearTarget({ target: conversation })),
);
```

**After**

```text
reaction PurgeClearsConversationSubscriptions
  when Trashing.purge (item)
  node = Conversing.getNodeByItem (item) otherwise skip
  check no Conversing.parentOf (node) otherwise skip      -- only the root post
  conversation = Conversing.getConversation (node) otherwise skip
  Subscribing.clearTarget (target: conversation)
```

**Notes**: Line for line, no change in meaning. A good case for the syntax: all
conditions come before the one action.

### R12. InvalidSessionIsRejected: the guard that runs on every request

Before any request that carries a session runs, answer `UNAUTHORIZED` if the
session is unknown, and end the session first if it has expired.

**Before**: `access/session.ts`, lines 11–26, and the view it uses, lines 7–9

```ts
export const InvalidSessionIsRejected = reaction(({ session, at }) =>
  receive({ session })
    .where(now(at))
    .then(
      where(
        Sessioning._isExpired({ session, at }).is({ expired: false }),
        no(activeUser({ session })),
      )
        .then(respond({ error: "UNAUTHORIZED" }))
        .named("unknown-session"),
      where(Sessioning._isExpired({ session, at }).is({ expired: true }))
        .then(Sessioning.end({ session }))
        .then(respond({ error: "UNAUTHORIZED" }))
        .named("expired-session"),
    ),
);
```

```ts
export const activeUser = view("the active user of (session)", ({ session }, { user }, _bindings) =>
  where(Sessioning._getUser({ session }).is({ user })),
).optional();
```

**After**

```text
-- NOT IN SYNTAX: `when any request (session)` (a trigger on every request with a
-- `session` input), and `fail` as a statement in a reaction (answering that request).

reaction ExpiredSessionIsRejected
  when any request (session)
  expired = Sessioning.isExpired (session, at: now)
  check expired = true otherwise skip
  Sessioning.end (session)
    on SESSION_NOT_FOUND: skip
  fail UNAUTHORIZED

reaction UnknownSessionIsRejected
  when any request (session)
  expired = Sessioning.isExpired (session, at: now)
  check expired = false otherwise skip
  check no activeUser (session) otherwise skip
  fail UNAUTHORIZED
```

**Notes**: Three gaps. (1) There is no trigger for "any request with a session".
(2) A reaction cannot answer a request; `fail` is a request statement, and in a
reaction it appears only under a call. (3) There is no if/else, so the two
outcomes became two reactions. Since every rewritten request starts with
`user = activeUser (session) otherwise UNAUTHORIZED` (C6), both answers here
duplicate the request's own; all this guard still has to do is end expired
sessions, and that still needs a trigger on "any request" and must not answer
(two answers would race). `no activeUser (session)` applies `no` to a view; the
syntax shows `no` only before a query (a guess). Small change: if
`Sessioning.end` refuses, the original gave no answer at all; this one answers
`UNAUTHORIZED`.

### R13. PublishedAssignmentAssignsAudienceStudents: `is.among`, branching on a value

When an assignment is published, assign it to every active student, or, for a
targeted assignment, to the active students in the targeted sections.

**Before**: `course/assignments.ts`, lines 102–116

```ts
export const PublishedAssignmentAssignsAudienceStudents = reaction(
  ({ assignment, audience, targets, user, section, at }) =>
    when(Assigning.publish({ at }).responds({ assignment, audience, targets })).then(
      where(is.among(audience, ["EVERYONE"]), Rostering._getActiveStudents({}).is({ user }))
        .then(Assigning.assign({ assignment, assignee: user, at }))
        .named("everyone"),
      where(
        is.among(audience, ["TARGETS"]),
        Rostering._getActiveStudents({}).is({ user, section }),
        is.among(section, targets),
      )
        .then(Assigning.assign({ assignment, assignee: user, at }))
        .named("targets"),
    ),
);
```

**After**

```text
reaction PublishedAssignmentAssignsEveryone
  when Assigning.publish (at) : (assignment, audience)
  check audience = "EVERYONE" otherwise skip
  for each student in Rostering.getActiveStudents ()
    Assigning.assign (assignment, assignee: student.user, at)
      on ASSIGNMENT_NOT_FOUND: fail
      on ASSIGNMENT_NOT_PUBLISHED: fail
      on RELEASE_ALREADY_EXISTS: skip

reaction PublishedAssignmentAssignsTargets
  when Assigning.publish (at) : (assignment, audience, targets)
  check audience = "TARGETS" otherwise skip
  for each student in Rostering.getActiveStudents ()
    check student.section in targets otherwise skip       -- NOT IN SYNTAX: `in` (list membership)
    Assigning.assign (assignment, assignee: student.user, at)
      on ASSIGNMENT_NOT_FOUND: fail
      on ASSIGNMENT_NOT_PUBLISHED: fail
      on RELEASE_ALREADY_EXISTS: skip
```

**Notes**: One reaction became two: there is no if/else, and no `or` to make one
loop (`audience = "EVERYONE" or student.section in targets`). `is.among(section,
targets)` ("is one of this list") has no form; I invented `in`. `assign` declares
three refusals, so the same three-line block repeats in each reaction; two of the
three cannot happen right after a publish. Commons calls `Assigning.assign` from
four reactions.

### R14. StaffSeatGrantsCourseStaff: a literal in the trigger, a role grant

When someone claims a staff seat and does not yet hold the course-staff role,
make sure the role exists and grant it.

**Before**: `course/roster.ts`, lines 84–99

```ts
export const StaffSeatGrantsCourseStaff = reaction(({ claimer, role }) =>
  when(Rostering.claimSeat({ user: claimer }).responds({ kind: "STAFF" }))
    .where(
      Roling._holdsRoleNamed({
        user: claimer,
        context: FORUM,
        name: COURSE_STAFF_ROLE,
      }).is({ held: false }),
    )
    .then(
      Roling.ensureRole({ name: COURSE_STAFF_ROLE, capabilities: STAFF_CAPABILITIES }).responds({
        role,
      }),
    )
    .then(Roling.grant({ user: claimer, context: FORUM, role })),
);
```

**After**

```text
reaction StaffSeatGrantsCourseStaff
  when Rostering.claimSeat (user: claimer) : (kind)
  check kind = "STAFF" otherwise skip
  held = Roling.holdsRoleNamed (user: claimer, context: "forum", name: "course-staff")
  check held = false otherwise skip
  role = Roling.ensureRole (name: "course-staff", capabilities: STAFF_CAPABILITIES)
  Roling.grant (user: claimer, context: "forum", role)
    on ROLE_NOT_FOUND: fail
    on GRANT_ALREADY_EXISTS: skip
```

**Notes**: The original matched a literal inside the trigger
(`.responds({ kind: "STAFF" })`); the candidate has no literals in `when`, so it
is a `check` on the next line. Same meaning, and arguably clearer.

### R15. DroppedStaffSeatRevokesCourseStaff: an implicit join between two reads

When a staff seat is dropped, take the course-staff role away from its holder if
they hold it.

**Before**: `course/roster.ts`, lines 100–107

```ts
export const DroppedStaffSeatRevokesCourseStaff = reaction(({ holder, role }) =>
  when(Rostering.dropSeat({}).responds({ kind: "STAFF", user: holder }))
    .where(
      Roling._getRoleByName({ name: COURSE_STAFF_ROLE }).is({ role }),
      Roling._getRoles({ user: holder, context: FORUM }).is({ role }),
    )
    .then(Roling.revoke({ user: holder, context: FORUM, role })),
);
```

**After**

```text
reaction DroppedStaffSeatRevokesCourseStaff
  when Rostering.dropSeat () : (kind, user: holder)
  check kind = "STAFF" otherwise skip
  role = Roling.getRoleByName (name: "course-staff") otherwise skip
  for each heldRole in Roling.getRoles (user: holder, context: "forum")
    check heldRole = role otherwise skip
    Roling.revoke (user: holder, context: "forum", role)
      on GRANT_NOT_FOUND: skip
```

**Notes**: The original joins by writing `role` twice (once from
`_getRoleByName`, once from `_getRoles`), meaning "the holder holds this role".
With no implicit equality, "is this value among a query's rows" needs a loop
plus a check. A membership condition (`check role in Roling.getRoles (...)`)
would read best but does not exist. Equivalent and shorter: drop the loop and
rely on `on GRANT_NOT_FOUND: skip`.

### R16. LeftMemberReleasesOpenTasks: `now`, fan-out with a filter

When a member leaves a task list, release every open task in that list assigned
to them.

**Before**: `tasks/lists.ts`, lines 96–104

```ts
export const LeftMemberReleasesOpenTasks = reaction(({ user, context, task, at }) =>
  when(TaskListMembership.revoke({ user, context }).responds({}))
    .where(
      now(at),
      TaskLists._getItems({ category: context }).is({ item: task }),
      Tasking._getTask({ task, at }).is({ assignee: user, state: "OPEN" }),
    )
    .then(Tasking.release({ task, at })),
);
```

**After**

```text
reaction LeftMemberReleasesOpenTasks
  when TaskListMembership.revoke (user, context)
  for each task in TaskLists.getItems (category: context)
    t = Tasking.getTask (task, at: now) otherwise skip
    check t.assignee = user and t.state = "OPEN" otherwise skip
    Tasking.release (task, at: now)
      on TASK_NOT_FOUND: fail
      on TASK_CANCELED: fail
```

**Notes**: `now(at)` captured one instant; I wrote `now` twice and assume it is
the same instant throughout (C7). The original matched `assignee: user` against
the trigger's `user` by reusing the name; here the equality is written out. Both
refusals are impossible after the read, hence `fail` (C2).

---

## Requests

### Q1. SetDisplayName: the simplest request

The signed-in user sets their display name.

**Before**: `forum/profiles.ts`, lines 82–90

```ts
export const SetDisplayName = endpoint(
  "/profiles/setDisplayName",
  ({ session, displayName, user }) =>
    receive({ session, displayName })
      .where(activeUser({ session }).is({ user }))
      .then(Profiling.setDisplayName({ user, displayName }))
      .then(respond({ user })),
  { input: { required: ["session", "displayName"] } },
);
```

**After**

```text
request profilesSetDisplayName (session, displayName)      -- /profiles/setDisplayName
  user = activeUser (session) otherwise UNAUTHORIZED
  Profiling.setDisplayName (user, displayName)
  answer (user)
```

**Notes**: The first line is new (C6). The input contract
(`{ input: { required: [...] } }`) has no form; I took every listed input as
required. Endpoints with defaults (`defaults: { details: "" }` in CreateTask,
for example) have no way to say so. A `PROFILE_NOT_FOUND` refusal answers that
code, as before.

### Q2. TrashItem: paired allow/deny, and not found

A moderator moves a post to the trash. Anyone else gets `FORBIDDEN`; a missing
post gives `NOT_FOUND`.

**Before**: `forum/moderation.ts`, lines 95–117 (`mayModerate` and
`mayNotModerate` are quoted in V2)

```ts
export const TrashItem = endpoint("/trash/trash", ({ session, item, user, at }) =>
  receive({ session, item }).then(
    where(
      now(at),
      activeUser({ session }).is({ user }),
      mayModerate({ user }),
      Posting._getPost({ post: item }),
    )
      .then(Trashing.trash({ item, by: user, at }))
      .then(respond({ item }))
      .named("success"),
    where(activeUser({ session }).is({ user }), mayNotModerate({ user }))
      .then(respond({ error: "FORBIDDEN" }))
      .named("forbidden"),
    where(
      activeUser({ session }).is({ user }),
      mayModerate({ user }),
      no(Posting._getPost({ post: item })),
    )
      .then(respond({ error: "NOT_FOUND" }))
      .named("missing"),
  ),
);
```

**After**

```text
request trashTrash (session, item)                        -- /trash/trash
  user = activeUser (session) otherwise UNAUTHORIZED
  check mayModerate (user) otherwise FORBIDDEN
  existing = Posting.getPost (post: item) otherwise NOT_FOUND
  Trashing.trash (item, by: user, at: now)
  answer (item)
```

**Notes**: Three disjoint branches (success, forbidden, missing) became one path
with two exits, and `mayNotModerate` is no longer needed. There is no positive
"exists" condition, so the existence check binds a name it never uses
(`existing`); the alternative is `check not no Posting.getPost (post: item)`.
`ITEM_ALREADY_TRASHED` answers its own code, as before. The path gives the odd
name `trashTrash` (C7).

### Q3. CreateThread: create, then start, passing outputs

Create a post and start a new conversation with it as the root.

**Before**: `forum/threads.ts`, lines 82–90

```ts
export const CreateThread = endpoint(
  "/threads/create",
  ({ session, content, user, at, post, conversation, node }) =>
    receive({ session, content })
      .where(now(at), activeUser({ session }).is({ user }))
      .then(Posting.create({ author: user, content, at }).responds({ post }))
      .then(Conversing.start({ item: post, at }).responds({ conversation, node }))
      .then(respond({ post, conversation, node })),
);
```

**After**

```text
request threadsCreate (session, content)                  -- /threads/create
  user = activeUser (session) otherwise UNAUTHORIZED
  post = Posting.create (author: user, content, at: now)
  (conversation, node) = Conversing.start (item: post, at: now)
  answer (post, conversation, node)
```

**Notes**: Reads as written; the up-front variable list and the hidden step rules
are gone. If `Conversing.start` refuses, the original keeps the new post
(threads.md: "its refusal or fault after Posting creation can leave an unplaced
post"); whether that still holds is up to the engine's transaction rule, and the
text does not show it.

### Q4. ReplyToThread: not found, a lock check, two steps

Reply under a node. A missing parent gives `PARENT_NODE_NOT_FOUND`; a locked
conversation gives `FORBIDDEN`; otherwise create the post and attach it.

**Before**: `forum/threads.ts`, lines 92–117

```ts
export const ReplyToThread = endpoint(
  "/threads/reply",
  ({ session, parent, content, user, conversation, at, post, node }) =>
    receive({ session, parent, content }).then(
      where(
        activeUser({ session }).is({ user }),
        Conversing._getConversation({ node: parent }).is({ conversation }),
        Locking._isLocked({ target: conversation }).is({ locked: false }),
        now(at),
      )
        .then(Posting.create({ author: user, content, at }).responds({ post }))
        .then(Conversing.reply({ item: post, parent, at }).responds({ node }))
        .then(respond({ post, node }))
        .named("reply"),
      where(
        activeUser({ session }),
        Conversing._getConversation({ node: parent }).is({ conversation }),
        Locking._isLocked({ target: conversation }).is({ locked: true }),
      )
        .then(respond({ error: "FORBIDDEN" }))
        .named("locked"),
      where(activeUser({ session }), no(Conversing._getConversation({ node: parent })))
        .then(respond({ error: "PARENT_NODE_NOT_FOUND" }))
        .named("missing-parent"),
    ),
);
```

**After**

```text
request threadsReply (session, parent, content)           -- /threads/reply
  user = activeUser (session) otherwise UNAUTHORIZED
  conversation = Conversing.getConversation (node: parent) otherwise PARENT_NODE_NOT_FOUND
  locked = Locking.isLocked (target: conversation)
  check locked = false otherwise FORBIDDEN
  post = Posting.create (author: user, content, at: now)
  node = Conversing.reply (item: post, parent, at: now)
  answer (post, node)
```

**Notes**: 26 lines became 8. The three original branches each repeated
`activeUser` and `_getConversation`; each is now said once. No change in meaning.
(threads.md describes this endpoint as using the views `placementOf` and
`readableConversation`; the code does not, and I followed the code.)

### Q5. GetPost: read-only, answering through a former

Anyone reads a post with its rendered HTML, unless it is missing or trashed.

**Before**: `forum/posts.ts`, lines 80–92; its views, lines 21–27; its former,
lines 33–41

```ts
export const GetPost = endpoint(
  "/posts/get",
  ({ post }) =>
    receive({ post }).then(
      where(readable({ post }))
        .then(respond({ post: thePost({ post }) }))
        .named("success"),
      where(notReadable({ post }))
        .then(respond({ error: "NOT_FOUND" }))
        .named("not-found"),
    ),
  { input: { required: ["post"] } },
);
```

```ts
export const readable = view("(post) is readable", ({ post }, _outputs, _bindings) =>
  where(Posting._getPost({ post }), Trashing._isTrashed({ item: post }).is({ trashed: false })),
).holds();
export const notReadable = view("(post) is not readable", ({ post }, _outputs, _bindings) => [
  where(Trashing._isTrashed({ item: post }).is({ trashed: true })),
  where(no(Posting._getPost({ post }))),
]).holds();
```

```ts
/** What is this post? */
export const thePost = former(
  "the post (post)",
  ({ post }, { author, content, createdAt, editedAt, rendered }) =>
    where(
      Posting._getPost({ post }).is({ author, content, createdAt, editedAt }),
      Formatting._getRendered({ target: post }).is({ rendered }),
    ).form({ author, content, createdAt, editedAt, rendered }),
);
```

**After**

```text
request postsGet (post)                                   -- /posts/get
  check readable (post) otherwise NOT_FOUND
  answer (post: thePost (post))

view readable (post)
  existing = Posting.getPost (post) otherwise false
  trashed = Trashing.isTrashed (item: post)
  check trashed = false otherwise false

read thePost (post) : optional (author, content, createdAt, editedAt, rendered)
  (author, content, createdAt, editedAt) = Posting.getPost (post) otherwise none
  rendered = Formatting.getRendered (target: post) otherwise none
```

**Notes**: `notReadable` (two alternatives) is gone; `otherwise` replaces it.
`answer (post: thePost (post))` uses a read as an answer value; the candidate
does not show how a read is used (a guess). The original former "promises
exactly one record" but joins `_getRendered` without `whether`; I could not tell
what happens when a post has no rendered text (probably a broken-promise error).
A `: (...)` read has no way to say "this lookup must succeed", so I declared it
`optional`, and `otherwise none` makes `rendered` optional too. Both are small
changes.

### Q6. AcceptInvitation: refusals become HTTP errors

A new member redeems an email invitation: verify it, create the account and
profile, then mark the invitation claimed.

**Before**: `access/auth.ts`, lines 90–103

```ts
export const AcceptInvitation = endpoint(
  "/auth/accept-invitation",
  ({ invitation, temporaryPassword, username, password, displayName, email, user }) =>
    receive({ invitation, temporaryPassword, username, password, displayName })
      .then(
        Inviting.verify({ invitation, credential: temporaryPassword, channel: "email" }).responds({
          address: email,
        }),
      )
      .then(Authenticating.register({ username, password, email }).responds({ user }))
      .then(Profiling.createProfile({ user, displayName, email }))
      .then(Inviting.claim({ invitation, credential: temporaryPassword, user }))
      .then(respond({ user })),
);
```

**After**

```text
request authAcceptInvitation (invitation, temporaryPassword, username, password, displayName)
                                                          -- /auth/accept-invitation
  verified = Inviting.verify (invitation, credential: temporaryPassword, channel: "email")
  user = Authenticating.register (username, password, email: verified.address)
  Profiling.createProfile (user, displayName, email: verified.address)
  Inviting.claim (invitation, credential: temporaryPassword, user)
  answer (user)
```

**Notes**: No `check` at all. Every failure is a refusal (`INVITATION_INVALID`,
`USERNAME_TAKEN`, `PROFILE_ALREADY_EXISTS`, ...), and by default each answers its
own code, which Commons maps to an HTTP status in
`src/assembly/http-policy.ts`. The original renamed verify's output
(`.responds({ address: email })`); without an assignment statement it is
`verified.address` twice. auth.md says a failure after `register` leaves the new
account in place; the text no longer shows whether that is so. The long
parameter list pushed the path comment onto its own line.

### Q7. DropSeat: a refusing action as the permission check

Staff drop a roster seat. The permission check is an action that refuses with
`FORBIDDEN`.

**Before**: `course/roster.ts`, lines 280–286

```ts
export const DropSeat = endpoint("/roster/drop", ({ session, seat, user, dropped }) =>
  receive({ session, seat })
    .where(activeUser({ session }).is({ user }))
    .then(Roling.requireCapability({ user, context: FORUM, capability: "roster:manage" }))
    .then(Rostering.dropSeat({ seat }).responds({ seat: dropped }))
    .then(respond({ seat: dropped })),
);
```

**After**

```text
request rosterDrop (session, seat)                         -- /roster/drop
  user = activeUser (session) otherwise UNAUTHORIZED
  Roling.requireCapability (user, context: "forum", capability: "roster:manage")
  dropped = Rostering.dropSeat (seat)
  answer (seat: dropped.seat)
```

**Notes**: The only Commons endpoint that checks permission this way; the
`FORBIDDEN` refusal answers the request. In the candidate,
`check mayManageRoster (user) otherwise FORBIDDEN` is just as short and does not
record an action, so the two styles converge. `dropSeat` has three outputs, so
`dropped` is a row.

### Q8. RegisterInitialAdmin: `compute` in a request, `is.among` on a boolean

One-time setup: with the right setup secret and no accounts yet, create the first
account and its profile.

**Before**: `access/auth.ts`, lines 66–84

```ts
export const RegisterInitialAdmin = endpoint(
  "/setup/register-admin",
  ({ setupSecret, username, password, displayName, email, valid, user }) =>
    receive({ setupSecret, username, password, displayName, email })
      .where(compute(computations.setupSecretMatches, { secret: setupSecret }, valid))
      .then(
        where(is.among(valid, [true]), Authenticating._getUserCount({}).is({ count: 0 }))
          .then(Authenticating.register({ username, password, email }).responds({ user }))
          .then(Profiling.createProfile({ user, displayName, email }))
          .then(respond({ user }))
          .named("success"),
        where(is.among(valid, [false]))
          .then(respond({ error: "UNAUTHORIZED" }))
          .named("unauthorized"),
        where(is.among(valid, [true]), no(Authenticating._getUserCount({}).is({ count: 0 })))
          .then(respond({ error: "CONFLICT" }))
          .named("initialized"),
      ),
);
```

**After**

```text
request setupRegisterAdmin (setupSecret, username, password, displayName, email)
                                                          -- /setup/register-admin
  valid = setupSecretMatches (secret: setupSecret)        -- application computation
  check valid = true otherwise UNAUTHORIZED
  userCount = Authenticating.getUserCount ()
  check userCount = 0 otherwise CONFLICT
  user = Authenticating.register (username, password, email)
  Profiling.createProfile (user, displayName, email)
  answer (user)
```

**Notes**: Three branches built from hand-made complements
(`is.among(valid, [true])` against `[false]`; `count: 0` against `no(count: 0)`)
became two checks. The administrator role itself is granted by R3, reacting to
`register`.

### Q9. DeletePost: the longest endpoint

An author deletes their own live post if it has no replies.

**Before**: `forum/posts.ts`, lines 120–165

```ts
export const DeletePost = endpoint(
  "/posts/delete",
  ({ session, post, user, node }) =>
    receive({ session, post }).then(
      where(
        activeUser({ session }).is({ user }),
        Posting._getPost({ post }),
        Trashing._isTrashed({ item: post }).is({ trashed: false }),
        Posting._getPost({ post }).is({ author: user }),
        Conversing._getNodeByItem({ item: post }).is({ node }),
        Conversing._hasChildren({ node }).is({ present: false }),
      )
        .then(Posting.delete({ post }))
        .then(respond({ post }))
        .named("delete"),
      where(
        activeUser({ session }).is({ user }),
        Posting._getPost({ post }),
        Trashing._isTrashed({ item: post }).is({ trashed: false }),
        Posting._getPost({ post }).is({ author: user }),
        Conversing._getNodeByItem({ item: post }).is({ node }),
        Conversing._hasChildren({ node }).is({ present: true }),
      )
        .then(respond({ error: "POST_HAS_REPLIES" }))
        .named("has-replies"),
      where(
        activeUser({ session }).is({ user }),
        Posting._getPost({ post }),
        Trashing._isTrashed({ item: post }).is({ trashed: false }),
        Posting._getPost({ post }).is.not({ author: user }),
      )
        .then(respond({ error: "FORBIDDEN" }))
        .named("forbidden"),
      where(
        activeUser({ session }),
        Posting._getPost({ post }),
        Trashing._isTrashed({ item: post }).is({ trashed: true }),
      )
        .then(respond({ error: "NOT_FOUND" }))
        .named("trashed"),
      where(activeUser({ session }), no(Posting._getPost({ post })))
        .then(respond({ error: "POST_NOT_FOUND" }))
        .named("missing"),
    ),
  { input: { required: ["session", "post"] } },
);
```

**After**

```text
request postsDelete (session, post)                       -- /posts/delete
  user = activeUser (session) otherwise UNAUTHORIZED
  existing = Posting.getPost (post) otherwise POST_NOT_FOUND
  trashed = Trashing.isTrashed (item: post)
  check trashed = false otherwise NOT_FOUND
  check existing.author = user otherwise FORBIDDEN
  node = Conversing.getNodeByItem (item: post) otherwise NOT_FOUND
  hasChildren = Conversing.hasChildren (node)
  check hasChildren = false otherwise POST_HAS_REPLIES
  Posting.delete (post)
  answer (post)
```

**Notes**: 46 lines became 11. One change in behavior: for a post with no
conversation node (a submission artifact), no original branch matched and the
request timed out (posts.md says so). The candidate forces an answer; I chose
`NOT_FOUND`, a guess (allowing the delete is the other option). The original
branches were disjoint, so checking in this order gives the same answers.

### Q10. Latest (submissions): self or staff, and answering `null`

A student reads their own latest submission for an assignment; staff who may view
all submissions can read anyone's; a missing submission answers `null`.

**Before**: `course/submissions.ts`, lines 85–129, and the view it uses, lines
14–19. (`mayViewAllSubmissions` and `isActiveStudent` are one-line views in
`access/policy.ts`, lines 85–93 and 230–234.)

```ts
export const Latest = endpoint(
  "/submissions/latest",
  ({ session, assignment, submitter, latest, user }) =>
    receive({ session, assignment, submitter }).then(
      where(
        activeUser({ session }).is({ user: submitter }),
        isActiveStudent({ user: submitter }),
        theLatestSubmission({ assignment, submitter }).is({ latest }),
      )
        .then(respond({ submission: latest }))
        .named("self-found"),
      where(
        activeUser({ session }).is({ user: submitter }),
        isActiveStudent({ user: submitter }),
        no(theLatestSubmission({ assignment, submitter })),
      )
        .then(respond({ submission: null }))
        .named("self-missing"),
      where(
        activeUser({ session }).is({ user }).is.not({ user: submitter }),
        mayViewAllSubmissions({ user }),
        isActiveStudent({ user: submitter }),
        theLatestSubmission({ assignment, submitter }).is({ latest }),
      )
        .then(respond({ submission: latest }))
        .named("staff-found"),
      where(
        activeUser({ session }).is({ user }).is.not({ user: submitter }),
        mayViewAllSubmissions({ user }),
        isActiveStudent({ user: submitter }),
        no(theLatestSubmission({ assignment, submitter })),
      )
        .then(respond({ submission: null }))
        .named("staff-missing"),
      where(
        activeUser({ session }).is({ user }).is.not({ user: submitter }),
        mayNotViewAllSubmissions({ user }),
      )
        .then(respond({ error: "NOT_FOUND" }))
        .named("latest-hidden"),
      where(activeUser({ session }), isNotActiveStudent({ user: submitter }))
        .then(respond({ error: "NOT_FOUND" }))
        .named("latest-missing"),
    ),
);
```

```ts
/** What is this learner's latest submission for this assignment? */
export const theLatestSubmission = view(
  "the latest submission for (assignment) by (submitter)",
  ({ assignment, submitter }, { latest }, _bindings) =>
    where(Submitting._getLatest({ assignment, submitter }).is({ latest })),
).optional();
```

**After**

```text
request submissionsLatest (session, assignment, submitter)         -- /submissions/latest
  user = activeUser (session) otherwise UNAUTHORIZED
  check isActiveStudent (user: submitter) otherwise NOT_FOUND
  check not (user != submitter and not mayViewAllSubmissions (user)) otherwise NOT_FOUND
  latest = Submitting.getLatest (assignment, submitter) otherwise none   -- NOT IN SYNTAX here
  answer (submission: latest)
```

**Notes**: Six branches became five lines, with two gaps. "Self or staff" needs
`or`; with only `and` and `not` it becomes a double negation that is hard to read
(`check user = submitter or mayViewAllSubmissions (user)` would be clear). In a
request, `otherwise` takes only an error code, so there is no way to answer
`null` for a missing row; I borrowed `otherwise none` from `read`. Eight Commons
endpoints answer `null` this way. `theLatestSubmission` only wrapped the query,
so I called the query directly.

---

## Views

### V1. activeUser: an optional view with an output

The user signed in with this session, if the session is live.

**Before**: `access/session.ts`, lines 7–9

```ts
export const activeUser = view("the active user of (session)", ({ session }, { user }, _bindings) =>
  where(Sessioning._getUser({ session }).is({ user })),
).optional();
```

**After**

```text
view activeUser (session) : (user)
  user = Sessioning.getUser (session) otherwise none
```

**Notes**: Each caller decides what a missing user means (`otherwise
UNAUTHORIZED` in a request, `otherwise skip` in a reaction). `otherwise none`
inside a view is my reading (C3). Called without `at`, `Sessioning._getUser`
compares against the concept's own clock (`sessioning.mongo.ts`), not the flow's
`now` that the guard (R12) uses; the rewrite keeps that.

### V2. mayModerate / mayNotModerate: alternatives, and the negated twin

A user may moderate if they hold the `moderate` capability, or if nobody can
administer yet (bootstrap).

**Before**: `access/policy.ts`, lines 7–23

```ts
export const mayModerate = view("(user) may moderate", ({ user }, _outputs, _bindings) => [
  where(
    Roling._hasCapability({ user, context: FORUM, capability: "moderate" }).is({ allowed: true }),
  ),
  where(
    Roling._hasCapabilityHolder({ context: FORUM, capability: "administer" }).is({
      present: false,
    }),
  ),
]).holds();

export const mayNotModerate = view("(user) may not moderate", ({ user }, _outputs, _bindings) =>
  where(
    Roling._hasCapability({ user, context: FORUM, capability: "moderate" }).is({ allowed: false }),
    Roling._hasCapabilityHolder({ context: FORUM, capability: "administer" }).is({ present: true }),
  ),
).holds();
```

**After**

```text
view mayModerate (user)
  canModerate = Roling.hasCapability (user, context: "forum", capability: "moderate")
  adminExists = Roling.hasCapabilityHolder (context: "forum", capability: "administer")
  check not (canModerate = false and adminExists = true) otherwise false

-- mayNotModerate is not needed: callers write `check mayModerate (user) otherwise FORBIDDEN`.
```

**Notes**: The original's two `where` blocks are alternatives (either one
suffices). The candidate has `and` and `not` but no `or`, so this is the De
Morgan form, which is hard to read; `check canModerate = true or adminExists =
false` would be clear. Parentheses for grouping are not stated either. The
negated twin disappears: Commons has 17 such views (`mayNot...`, `isNot...`,
`notReadable`, `didNotAuthor`, `doesNotBelongToList`), used 142 times.

### V3. otherUsersMentionedIn: a view that returns many rows

The accounts a post mentions by username, other than its author.

**Before**: `forum/notifications.ts`, lines 65–73

```ts
export const otherUsersMentionedIn = view(
  "the other users mentioned in (post)",
  ({ post }, { user }, { handle }) =>
    where(
      Posting._getMentions({ post }).is({ handle }),
      Authenticating._getByUsername({ username: handle }).is({ user }),
      Posting._getPost({ post }).is.not({ author: user }),
    ),
).many();
```

**After**

```text
view otherUsersMentionedIn (post) : many (user)            -- NOT IN SYNTAX: `: many` on a view
  p = Posting.getPost (post) otherwise none
  for each handle in Posting.getMentions (post)
    user = Authenticating.getByUsername (username: handle) otherwise skip
    check user != p.author otherwise skip
```

**Notes**: A candidate view returns at most one row (`: (outputs)`), and nothing
in a body emits a row. I wrote `: many` and assumed that each pass through the
loop that reaches the end emits one row with the output names. Three reactions
use this view (R5 and two others), and `publicThreadPosts` in F2 is another
many-row view.

---

## Formers (reads)

### F1. theGradebook: nested `each` twice, `whether`, ordering

The whole gradebook: every grade item, and every active student (sorted by roster
name) with one cell per item holding the grade if there is one.

**Before**: `course/grades.ts`, lines 99–132

```ts
/** What is the course gradebook? */
export const theGradebook = former(
  "the gradebook ()",
  (
    _inputs,
    { item, label, maxPoints, user, section, rosterName, email, cellItem, grade, score, status },
  ) =>
    form({
      items: each(Itemizing._getItems({}).is({ item, label, maxPoints })).form({
        item,
        label,
        maxPoints,
      }),
      learners: each(Rostering._getActiveStudents({}).is({ user, section, rosterName, email }))
        .arranged(rosterName, "ascending")
        .form({
          learner: user,
          rosterName,
          email,
          section,
          cells: each(Itemizing._getItems({}).is({ item: cellItem }))
            .where(
              whether(
                Grading._getGrade({ learner: user, item: cellItem }).is({
                  grade,
                  score,
                  status,
                }),
              ),
            )
            .form({ item: cellItem, grade, score, status }),
        }),
    }),
);
```

**After**

```text
read theGradebook () : (items, learners)
  items: each item in Itemizing.getItems ()
  learners: each student in Rostering.getActiveStudents ()    -- NOT IN SYNTAX: sort by rosterName
    learner = student.user
    cells: each cell in Itemizing.getItems ()
      (grade, score, status) = Grading.getGrade (learner: student.user, item: cell.item) otherwise none
```

**Notes**: Much shorter: no variable list up front and no repeated field lists.
`whether(...)` maps cleanly to `otherwise none`. Gaps: (1)
`.arranged(rosterName, "ascending")` has no form (Commons sorts in four places).
(2) Nested lists have no field list (C4), so each row keeps all of its query's
columns: learner rows also get `user` and `seat`, and cells also get `label` and
`maxPoints`. That changes the response, and nothing can remove them. (3) Renaming
`user` to `learner` needs `learner = student.user`, which is not a listed
statement.

### F2. theHomeFeedByActivity: `whether`, nested `each`, a former as a field, a spliced former, statistics

The home feed: each readable root conversation in activity order, with its
category, tags, lock and accepted-answer state, a post summary, and thread
statistics (reply count, latest activity, participants).

**Before**: `forum/feed.ts`, lines 9–42, with its helpers from
`forum/fragments.ts`, lines 29–39, 41–49, and 51–68 (`intact` is a one-line view,
`forum/threads.ts`, lines 18–20)

```ts
/** What is the home feed ordered by activity? */
export const theHomeFeedByActivity = former(
  "the home feed by activity ()",
  (_inputs, { conversation, root, item, createdAt, locked, resolved, home, tag, tagName }) =>
    each(
      Conversing._getConversationsByLastActivity({}).is({
        conversation,
        root,
        item,
        createdAt,
      }),
    )
      .where(
        intact({ item }),
        Locking._isLocked({ target: conversation }).is({ locked }),
        Resolving._isResolved({ question: item }).is({ resolved }),
        whether(Categorizing._getHome({ item }).is({ home })),
      )
      .form({
        conversation,
        root,
        item,
        createdAt,
        category: home,
        tags: each(Tagging._getTags({ target: item }).is({ tag, name: tagName })).form({
          tag,
          name: tagName,
        }),
        locked,
        resolved,
        post: thePostSummaryOf({ item }),
      })
      .splicing(theThreadStatsOf({ conversation })),
);
```

```ts
/** What summary describes this post? */
export const thePostSummaryOf = former(
  "the post summary of (item)",
  ({ item }, { author, content, createdAt, editedAt }) =>
    where(Posting._getPost({ post: item }).is({ author, content, createdAt, editedAt })).form({
      author,
      content,
      createdAt,
      editedAt,
    }),
).optional();
```

```ts
export const publicThreadPosts = view(
  "the public posts in (conversation)",
  ({ conversation }, { node, item, author, createdAt }, _bindings) =>
    where(
      Conversing._getThread({ conversation }).is({ node, item }),
      intact({ item }),
      Posting._getPost({ post: item }).is({ author, createdAt }),
    ),
).many();
```

```ts
/** What statistics describe this conversation? */
export const theThreadStatsOf = former(
  "the thread stats of (conversation)",
  ({ conversation }, { replyNode, replyItem, activityItem, activityAt, partItem, participant }) =>
    form({
      replyCount: each(publicThreadPosts({ conversation }).is({ node: replyNode, item: replyItem }))
        .where(Conversing._parentOf({ node: replyNode }))
        .count(),
      lastActivityAt: each(
        publicThreadPosts({ conversation }).is({ item: activityItem, createdAt: activityAt }),
      )
        .arranged(activityAt, "descending")
        .first(activityAt),
      participants: each(
        publicThreadPosts({ conversation }).is({ item: partItem, author: participant }),
      ).distinct(participant),
    }),
);
```

**After**

```text
read theHomeFeedByActivity () : many (conversation, root, item, createdAt, category, tags,
                                      locked, resolved, post, stats)
  each c in Conversing.getConversationsByLastActivity ()
    check intact (item: c.item) otherwise skip
    locked = Locking.isLocked (target: c.conversation)
    resolved = Resolving.isResolved (question: c.item)
    category = Categorizing.getHome (item: c.item) otherwise none
    tags: each tag in Tagging.getTags (target: c.item)
    post = thePostSummaryOf (item: c.item) otherwise skip
    stats = theThreadStatsOf (conversation: c.conversation)      -- was spliced into the row

read thePostSummaryOf (item) : optional (author, content, createdAt, editedAt)
  (author, content, createdAt, editedAt) = Posting.getPost (post: item) otherwise none

read theThreadStatsOf (conversation) : (replyCount, lastActivityAt, participants)
  replyCount = count each p in publicThreadPosts (conversation)       -- NOT IN SYNTAX: count with a filter
    check not no Conversing.parentOf (node: p.node) otherwise skip
  lastActivityAt = latest createdAt in publicThreadPosts (conversation)   -- NOT IN SYNTAX: newest value
  participants = distinct author in publicThreadPosts (conversation)      -- NOT IN SYNTAX: distinct values
```

**Notes**: The least expressible piece of Commons. (1) The candidate `read` shows
no way to filter rows (`.where(intact(...))`); I used `check ... otherwise skip`
(C4). (2) `post: thePostSummaryOf(...)` without `whether` drops the row when the
root post is gone (feed.md: "Feed rows still omit that conversation because they
require root-post presentation"), so `otherwise skip`, not `none`. (3)
`.splicing(...)` merges another former's fields into this row; there is no form,
so the statistics became a nested `stats` field, which changes the response
shape. (4) In `theThreadStatsOf`: `count` exists only for a whole query, but this
count is filtered (replies only); "newest value after sorting"
(`.arranged(...).first(...)`) and distinct values have no form. (5)
`publicThreadPosts` is a many-row view (V3's gap). (6) The query also returns a
`lastActivityAt` column; the header leaves it out (C4). The positive test "has a
parent" needs `not no`.

### F3. theTaskList: `compute`, nested `each`, `count` with a filter, optional

One task list: its title, its members (decoded from its name), who still belongs,
and how many tasks are open.

**Before**: `tasks/lists.ts`, lines 20–43

```ts
/** What is this task list, for whom, and who is still in it? */
export const theTaskList = former(
  "the task list (list) at (at)",
  ({ list, at }, { key, description, roster, member, memberName, present, openTask }) =>
    where(
      TaskLists._getCategoryDetail({ category: list }).is({ name: key, description }),
      compute(computations.taskListMembers, { key }, roster),
    ).form({
      list,
      title: description,
      members: each(
        Profiling._getProfilesOf({ users: roster }).is({ user: member, displayName: memberName }),
      ).form({ user: member, displayName: memberName }),
      present: each(
        TaskListMembership._getHoldersOfRoleNamed({
          context: list,
          name: TASK_LIST_MEMBER_ROLE,
        }).is({ user: present }),
      ).form({ user: present }),
      openTasks: each(TaskLists._getItems({ category: list }).is({ item: openTask }))
        .where(Tasking._getTask({ task: openTask, at }).is({ state: "OPEN" }))
        .count(),
    }),
).optional();
```

**After**

```text
read theTaskList (list, at) : optional (list, title, members, present, openTasks)
  detail = TaskLists.getCategoryDetail (category: list) otherwise none
  title = detail.description
  roster = taskListMembers (key: detail.name)                  -- application computation
  members: each member in Profiling.getProfilesOf (users: roster)
  present: each holder in TaskListMembership.getHoldersOfRoleNamed (context: list, name: "task-list-member")
  openTasks = count each task in TaskLists.getItems (category: list)    -- NOT IN SYNTAX: count with a filter
    t = Tasking.getTask (task, at) otherwise skip
    check t.state = "OPEN" otherwise skip
```

**Notes**: The candidate's `count` counts a query's rows; this one counts only
open tasks, so I wrote a counted loop. `members` rows also carry `bio` and
`avatar` (C4); that exposes more data than the original did. Renaming
`description` to `title` uses a plain assignment. `list` is both an input and an
output field. `present` rows are `(user)`, as before.

---

## What the rewrite showed

### Overall

Requests gain the most. Each condition is said once, the `mayX` / `mayNotX`
pairs disappear (Commons has 17 negated twin views, used 142 times), and a
refusal answering its own code removes all plumbing from AcceptInvitation (Q6).
DeletePost went from 46 lines to 11, ReplyToThread from 26 to 8, TrashItem from
23 to 6. Reactions whose conditions all come before one action (R2, R11, R14)
translate line for line. Reactions with several independent, conditional
branches (R8, R12, R13) are where the candidate struggles. Across all 32
examples, roughly 630 quoted lines of TypeScript (helpers included) became about
280 non-comment lines.

### Constructs that came up most

- `check`: 42 lines. 16 of them test a value bound on the line just above from a
  one-column query (`x = Q (...)`, then `check x = false`), because a query
  cannot appear inside a condition.
- `otherwise skip`: 46 times, nearly all in reactions, on optional lookups and
  checks.
- Refusal handlers in reactions: 26 lines (`on X: skip` 17, `on X: fail` 9), many
  for refusals that cannot happen at that point.
- `user = activeUser (session) otherwise UNAUTHORIZED`: first line of 7 of the 10
  requests; 147 of Commons' 184 endpoints read the session.
- `check <permission view> otherwise FORBIDDEN`, replacing every allow/deny pair.
- `for each`: 9 fan-outs. Nested `each` in reads: 7.

### Awkward or not expressible

1. **No conditional block inside a body.** `check ... otherwise skip` ends the
   whole reaction, so a branch with its own condition cannot sit among
   unconditional steps. PurgeClearsCoreForumState (R8) became three reactions,
   InvalidSessionIsRejected (R12) two, PublishedAssignmentAssignsAudienceStudents
   (R13) two. Elsewhere a condition was traded for an absorbed refusal (R8,
   PurgedPostClearsResolutions R10). DeletedPostClearsSatellites (R9) works only
   because its conditional branch happens to be last.
2. **`skip` means three things** (C1): stop the reaction, next row, or "the call
   did nothing, carry on". The correctness of R4, R8, R10, R13, R15, and R16
   depends on which one applies where.
3. **`on X: fail` in a reaction** (C2): the syntax does not say whether it undoes
   the action that triggered the reaction. NotificationQueuesEmail (R6) changes
   meaning if it does.
4. **Every declared refusal must be handled in a reaction**, including impossible
   ones: 26 handler lines across the 16 reactions; R13 repeats the same
   three-line block in both reactions.
5. **No `or`.** mayModerate (V2) and Latest (Q10) needed double negations; R13
   split in two.
6. **No membership test.** `is.among(x, list)` became an invented `in` (R13);
   "this value is among a query's rows" needs a loop plus a check
   (DroppedStaffSeatRevokesCourseStaff, R15).
7. **No trigger for "every request with a session", and a reaction cannot answer
   a request** (InvalidSessionIsRejected, R12).
8. **No view that returns many rows** (otherUsersMentionedIn V3, used by R5;
   `publicThreadPosts` in F2).
9. **`otherwise` inside a view is undefined** (C3): V1, V2, V3, `readable` (Q5),
   `isNotMentionedIn` (R4), `isNotYetNotifiedAbout` (R5).
10. **No positive "a row exists" condition**: an unused binding (TrashItem Q2,
    GetPost Q5, DeletePost Q9) or `not no` (F2).
11. **A query cannot be used inside a condition**, so every boolean query costs
    two lines (R3, R8, R9, R12, R14, Q4, Q5, Q8, Q9, V2, and others).
12. **A request cannot answer `null` for a missing row** (Latest Q10; 8 Commons
    endpoints do this).
13. **Reads.** No way to filter rows (F2), sort (theGradebook F1; 4 places in
    Commons), count with a filter (F2, F3), take the newest value (F2), take
    distinct values (F2), splice another read's fields into a row (F2; also
    theHomeFeedByCreation, theThreadContext, theWatchedThreadsOf, theInboxOf),
    choose or rename fields in a nested list (F1, F3), or say "this lookup must
    succeed" in a one-row read (thePost, Q5).
14. **No plain assignment** (`a = b.c`): needed to rename fields in reads (F1,
    F3); in AcceptInvitation (Q6) it forces `verified.address` twice.
15. **No form for application computations** (R6, R7, Q8, F3); written as view
    calls.
16. **No constants or list literals**: `INITIAL_ADMIN_CAPABILITIES` (R3),
    `STAFF_CAPABILITIES` (R14).
17. **No form for endpoint input contracts** (required inputs, defaults): Q1;
    also CreateDraft, CreateTask, SectionsCreate, GradesRecord.
18. **Names taken from paths read oddly** (`trashTrash`, `authAcceptInvitation`,
    `setupRegisterAdmin`), and long parameter lists push the path comment onto
    its own line (Q6, Q8). Wrapping a long call or header over lines is not
    specified (R6, F2).
19. **Triggers, guessed** (C5): `()` for "any inputs", `: (part: name)` to rename
    an output, leaving out `: (...)` (R3, R4, R7, R15).
20. **The order of several reactions to one action is unspecified**, which starts
    to matter as soon as one reaction is split (R8).
21. **Two triggers sharing one body must be written twice** (R3 and
    BootstrapAdminOnLogin; R7 and ExtendedTaskListAdmitsItsMembers), as in the
    original.
22. **`no` and `for each` applied to a view** (R12, R5): the syntax shows both
    only for queries.
23. **Using a read as an answer value** (`answer (post: thePost (post))`) is not
    shown (Q5, and every read-only request).
24. **Forced answers where the original hung**: DeletePost (Q9) timed out for a
    post without a conversation node; the rewrite must pick an answer.

### What I could not determine in Commons

- **thePost (Q5)** promises exactly one record but joins `_getRendered` without
  `whether`. What happens when a post has no rendered text?
- **PurgeClearsCoreForumState (R8)**: do a branch's conditions see the state
  before or after a sibling branch's `Posting.delete`? I relied on purge.md's
  wording.
- **Latest (Q10)**: the `latest-hidden` and `latest-missing` branches can both
  match (a user without the capability asking about an inactive student). Both
  answer `NOT_FOUND`; whether two answers to one request is an error, I could
  not tell.
- **InvalidSessionIsRejected (R12)**: if `Sessioning.end` refuses, nothing
  answers; I assume the request times out.
- **A former used as a field without `whether`** (`post:` in the feed, F2): drop
  the row or answer null? feed.md says the row is dropped, and I followed it.
- **`earlier`, `refused`, and `returned` never appear in authored Commons code.**
  `earlier` shows up only in the generated read-back, as part of lowering
  multi-step endpoints, so no example here could exercise those words, and no
  Commons reaction reacts to a refusal.
- **threads.md** describes ReplyToThread (Q4) with views the code does not use.
