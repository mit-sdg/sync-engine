# Commons compositions in language v6

The 32 Commons examples from `commons-before-after.md`, rewritten in the
composition language draft v6 (`language-v6.md`). Each example has: what it
does, **Before** (copied unchanged from `commons-before-after.md`), **After**
(language v6), and **Notes**. For reactions, the Notes give section 9's build
warnings and the refusals that would be faults (section 6). For requests, the
Notes say whether every answer matches the original, and exactly where and
why one does not. "v5" means `language-v5-examples.md`.

## Conventions and readings

Conventions, as before:

- Queries drop the `_` prefix and keep their Commons names
  (`_getPost` becomes `Posting.getPost`).
- Error codes are UpperCamel (`NOT_FOUND` becomes `NotFound`).
- String literals become UpperCamel values only where the concept has a fixed
  set: Assigning's audience (`Everyone`, `Targets`), Rostering's seat kind
  (`Staff`), Tasking's state (`Open`). Notification kinds, the invitation
  channel, capabilities, and role names stay strings.
- Requests keep the Commons path with `at`. Every request input is used in a
  call, so its type is inferred.

Readings I chose; the Notes refer to them as (M1), (M2), and so on.

- **(M1) Siblings are app-wide**, as before: for each reaction I checked
  every Commons `when` reaction on its trigger (`Trashing.purge` has ten,
  `Conversing.reply` four, `Posting.edit` three, `Posting.create`,
  `Authenticating.authenticate`, `Assigning.publish`, and `Rostering.claimSeat`
  two each). "Reads" means lookups; an action call is not a read.
- **(M2) "Looking it up first" means a lookup of that identity in the concept
  that owns it, earlier on the same path** (section 5: "Passing a client's
  identity to an action without looking it up first draws a build warning").
  Q2 looks the item up in Posting before calling Trashing; Q4 looks the parent
  up in Conversing; Q6 looks the invitation up in Inviting; Q9 looks the post
  up in Posting.
- **(M3) Commons' Sessioning takes a token.** v6 makes a session a value, as
  in the repo's `concepts/examples/Sessioning.concept`. I keep Commons' query
  and action names (`getUser`, `isExpired`, `end`) with a token for `session`.
  As in Commons' code, `isExpired` of an unknown token is `false`.
- **(M4) A malformed identity, or one of the wrong kind, is rejected when the
  request is decoded.** The draft does not name the code it answers. Commons
  identities are strings, so the original treated such an input as unknown
  (for example, `POST_NOT_FOUND`). This is the one difference every request
  with an identity input shares, and it applies only to input no Commons
  client sends.
- **(M5) "Would fault"** lists the refusals a reaction calls without a
  handler. Unless the Notes say otherwise, each is ruled out by the head or
  an `if`. A non-member passed to an action is now a fault at the call
  boundary, so a concept's own "not found" refusal can no longer be reached
  from a composition that looks up first; such refusals are left out of
  these lists.

## Shared declarations

Constants, computations, one view, and the concept that owns the forum.
`activeUser` is V1; `rootConversationOf` is with R8.

```text
constant adminRole = "administrator"
constant initialAdminCapabilities = ["administer", "moderate", "pin", "roster:manage",
                                     "late-days:manage", "calendar:view-staff",
                                     "student-notes:manage"]
constant courseStaffRole = "course-staff"
constant staffCapabilities = ["roster:manage", "assignments:manage", "submissions:view-all",
                              "grades:manage", "grades:view-all", "late-days:manage",
                              "student-notes:manage", "calendar:view-staff"]
constant taskListMemberRole = "task-list-member"

computation notificationMailText (notification: Notifying.Notification) : (text: String)
computation notificationMailHtml (notification: Notifying.Notification) : (html: String)
computation setupSecretMatches (secret: String) : (matches: Flag)
computation taskListMembers (key: String) : (members: set of Authenticating.User)

view intact (item)
  where not Trashing.isTrashed (item)
```

**The forum as an identity.** Commons binds Roling's `Context` to
`Conversing.Conversation` but passes the string `"forum"` for every
course-wide role; with identity-only parameters that does not type-check. A
small concept owns the forum, and the startup flow makes sure it exists:

```text
-- Hosting.concept (new)

concept Hosting

purpose
  Give the whole forum an identity, so that roles and pins can apply to the
  forum or to one conversation alike.

principle
  When Commons starts, it makes sure Hosting has its forum. Staff hold their
  roles in that forum; checking a capability "in the forum" passes the forum's
  identity, as checking it in a conversation passes that conversation's.

state
  a set of Forums

  a Home with
    a Forum

actions
  ensureForum ()
    creates a forum and makes it home, unless there is a home already

queries
  forum () : (Forum)
```

```text
-- app.sync (the lines that change)
concepts
  Hosting
  Roling [User = Authenticating.User, Context = Hosting.Forum or Conversing.Conversation]
  Pinning [Item = Posting.Post, Scope = Hosting.Forum or Conversing.Conversation]
  Roling as TaskListMembership [User = Authenticating.User, Context = TaskLists.Category]

-- startup.sync
reaction StartedEnsuresForum
  when started
  then Hosting.ensureForum ()
```

`when started` is the natural form now: the startup flow runs on every start
before any request, and `ensureForum` does nothing when the home already
exists, so restarts are safe. `Home` is a plain singleton, so the startup
commit fails if no forum was made (SSF's startup rule). In v5, Hosting's
implementation had to create the forum itself. `Hosting.forum ()` is a `: (…)`
query, never missing, so v6 now says it may be passed as an argument:
`Roling.hasCapability (user, context: Hosting.forum (), capability: "moderate")`.
`StartedEnsuresForum` has no siblings and draws no warnings; `ensureForum`
refuses nothing.

---

## Reactions

Reactions take their identities from triggers and lookups, never from a
client, so v6's new request warning does not apply to them. Their text is
the same as v5's, except where the Notes say otherwise.

### R1. CreatedPostRefreshesDerivedContent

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
  then
    Formatting.setSource (target: post, source: content)
    Linking.setLinksFrom (source: post, content)
```

**Notes**: As in v5. **Warnings: none.** **Would fault: none.**

### R2. TrackReplyUnread

When someone replies, register the reply for unread tracking in its
conversation.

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
  conversation = Conversing.getConversation (node)
  then Tracking.register (item, scope: conversation)
```

**Notes**: As in v5. **Warnings: none.** **Would fault:**
`ItemAlreadyRegistered` (only placement registers, and a reply refuses an
item already placed). It is not among `/threads/reply`'s error codes, where
Commons' generated wire type listed it.

### R3. BootstrapAdminOnRegister

When the very first account registers (or, in its twin, signs in) and nobody
can administer yet, make sure the administrator role exists and grant it to
that account.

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
reaction BootstrapAdmin
  when Authenticating.register () : (user) or Authenticating.authenticate () : (user)
  where Authenticating.getUserCount () = 1
  where not Roling.hasCapabilityHolder (context: Hosting.forum (), capability: "administer")
  then
    role = Roling.ensureRole (name: adminRole, capabilities: initialAdminCapabilities)
    Roling.grant (user, context: Hosting.forum (), role)
```

**Notes**: As in v5. One reaction replaces `BootstrapAdminOnRegister` and
`BootstrapAdminOnLogin`. **Warning, on `authenticate` (stale head):** its head
reads Roling, its body acts on Roling, and the sibling
`RepairInitialAdminRosterBootstrapOnLogin` writes Roling. The two heads
exclude each other, so this is a false alarm. **Would fault:** `grant`'s
`RoleNotFound` and `GrantAlreadyExists`.

### R4. ReplyNotifiesWatchers

When someone replies, notify every subscriber of the conversation except the
reply's author, the parent post's author, and anyone mentioned in the reply.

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
  conversation = Conversing.getConversation (node: parent)
  replyAuthor = Posting.getPost (post: item).author
  parentItem = Conversing.getItem (node: parent)
  parentAuthor = Posting.getPost (post: parentItem).author
  for each subscriber in Subscribing.getSubscribers (target: conversation)
  username = Authenticating.getById (user: subscriber).username
  where subscriber != replyAuthor and subscriber != parentAuthor
  where not Posting.isMentioned (post: item, handle: username)
  then Notifying.notify (recipient: subscriber, kind: "followed_reply", subject: item,
                         link: item, at)
```

**Notes**: As in v5, which restored parity: the subscriber's username is
bound in the head, so a subscriber without an account is left out, as the
original's `isNotMentionedIn` required. Every operand of `!=` is bound in the
head, so none is maybe-missing. **Warnings: none.** Its siblings
`ReplyNotifiesParentAuthor` and `ReplyMentionsNotify` also write Notifying,
but only by adding notifications, which the runtime check ignores. **Would
fault: none.**

### R5. EditMentionsNotify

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
  when Posting.edit (post, at)
  for each mentioned in otherUsersMentionedIn (post)
  where not Notifying.hasFor (user: mentioned, subject: post)
  then Notifying.notify (recipient: mentioned, kind: "mention", subject: post, link: post, at)
```

**Notes**: As in v5. **Warnings: none.** No sibling on `Posting.edit` writes
Notifying, which this head reads. **Would fault: none.**

### R6. NotificationQueuesEmail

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
  after Notifying.notify (recipient, at) : (notification)
  email = Authenticating.getById (user: recipient).email
  text = notificationMailText (notification)
  html = notificationMailHtml (notification)
  then Mailing.enqueue (key: notification, recipient: email,
                        subject: "New Commons notification", text, html, at)
```

**Notes**: As in v5. Recorded in the notification's commit, run once in its
own flow, failures logged and never part of the request's answer. **Warnings:
none.** **Would fault:** `MailRecipientInvalid`, in the `after` flow, so it is
logged and the notification stays.

### R7. OpenedTaskListAdmitsItsMembers

When a task list is opened (or, in its twin, renamed), decode its member set
from its name and grant membership to every member who has a profile.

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
reaction TaskListAdmitsItsMembers
  when TaskLists.ensureCategory (name: key) : (category: list)
    or TaskLists.renameCategory (name: key) : (category: list)
  roster = taskListMembers (key)
  role = TaskListMembership.getRoleByName (name: taskListMemberRole)
  for each profile in Profiling.getProfilesOf (users: roster)
  then TaskListMembership.ensureGrant (user: profile.user, context: list, role)
```

**Notes**: As in v5. **Warnings: none.** **Would fault:** `RoleNotFound`.

### R8. PurgeClearsCoreForumState

When a moderator purges a trashed item, delete the post and clear its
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
  then
    if let conversation = rootConversationOf (item) where Locking.isLocked (target: conversation)
      Locking.unlock (target: conversation)
    if Locking.isLocked (target: item)
      Locking.unlock (target: item)
    Formatting.clear (target: item)
    Linking.clearLinks (source: item)
    Linking.clearBacklinks (target: item)
    Flagging.clearTarget (target: item)
    Tracking.unregister (item)
    if exists Posting.getPost (post: item)
      Posting.delete (post: item)
    else if let node = Conversing.getNodeByItem (item) where not Conversing.hasChildren (node)
      Conversing.remove (node)

view rootConversationOf (item) : optional (conversation)
  node = Conversing.getNodeByItem (item)
  where no Conversing.parentOf (node)
  conversation = Conversing.getConversation (node)
```

**Notes**: As in v5. The delete stays last, so nothing reads Conversing after
R9 (set off by the delete) writes it. **Warnings: none.** **Flow tree,
duplicate calls:** through R9 this body clears Bookmarking, Pinning,
Reacting, and Tagging, which four other purge reactions also clear. v6 now
says the runtime check ignores removals, so these never fault in tests.
**Would fault:** `TargetNotLocked` (twice, each under `isLocked`). The other
refusals in v5's list (`PostNotFound`, `NodeNotFound`) are membership
failures, now faults at the call boundary (M5); `NodeHasChildren` is ruled
out by the `where`.

### R9. DeletedPostClearsSatellites

When a post is deleted, clear what eight other concepts hold about it, and
remove its conversation node if it has no replies.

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
  then
    Formatting.clear (target: post)
    Reacting.clearTarget (target: post)
    Pinning.clearItem (item: post)
    Bookmarking.clearItem (item: post)
    Tagging.clearTarget (target: post)
    Tracking.unregister (item: post)
    Linking.clearLinks (source: post)
    Linking.clearBacklinks (target: post)
    if let node = Conversing.getNodeByItem (item: post) where not Conversing.hasChildren (node)
      Conversing.remove (node)
```

**Notes**: As in v5. **Warnings: none.** **Would fault:** `NodeHasChildren`
(ruled out by the `where`).

### R10. PurgedPostClearsResolutions

When a post is purged, clear its accepted answer if it was a question, and
clear the resolution of every other question it answered.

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
  then
    if exists Resolving.getResolution (question: item)
      Resolving.clear (question: item)
    for each question in Resolving.getQuestionsAnswered (answer: item) where question != item
      Resolving.clear (question)
```

**Notes**: As in v5. **Warnings: none.** **Would fault:**
`ResolutionNotFound` (both calls follow a read of the resolution).

### R11. PurgeClearsConversationSubscriptions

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
  conversation = rootConversationOf (item)
  then Subscribing.clearTarget (target: conversation)
```

**Notes**: As in v5. **Warnings: none** (its head reads Conversing, but its
body acts on Subscribing). **Would fault: none.**

### R12. InvalidSessionIsRejected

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
-- Most requests: their first line rejects an unknown or expired session.
--   user = activeUser (session) otherwise Unauthorized

-- A request that must also end an expired session at once:
request setDisplayName (session, displayName) at "/profiles/setDisplayName"
  if Sessioning.isExpired (session, at: now)
    Sessioning.end (session)
    commit error Unauthorized
  user = activeUser (session) otherwise Unauthorized
  Profiling.setDisplayName (user, displayName)
  answer (user)
```

**Notes**: Same text as v5; its answers now match the original. The session
is a token (M3), so an unknown or ended token reads as none and answers
`Unauthorized`, as the guard did; v5 answered `NotFound` at decode. The
explicit branch keeps `Sessioning.end`'s write and answers `Unauthorized`,
the original's `expired-session` branch. `isExpired` of an unknown token is
`false`, so the branch skips it and the next line answers `Unauthorized`, the
original's `unknown-session` branch. What is still not the same: three lines
per request that wants it, and the two clocks (V1's `getUser` uses
Sessioning's own; this branch uses `now`). `Sessioning.end`'s
`SessionNotFound` cannot happen after `isExpired` found the token.

### R13. PublishedAssignmentAssignsAudienceStudents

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
reaction PublishedAssignmentAssignsAudienceStudents
  when Assigning.publish (at) : (assignment, audience, targets)
  for each student in Rostering.getActiveStudents ()
  where audience = Everyone or (audience = Targets and student.section in targets)
  then
    Assigning.assign (assignment, assignee: student.user, at)
      on ReleaseAlreadyExists: ignore
```

**Notes**: As in v5. **Warnings: none.** **Would fault:**
`AssignmentNotPublished` (it was just published); `AssignmentNotFound` is now
a membership fault (M5).

### R14. StaffSeatGrantsCourseStaff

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
  where kind = Staff
  where not Roling.holdsRoleNamed (user: claimer, context: Hosting.forum (),
                                   name: courseStaffRole)
  then
    role = Roling.ensureRole (name: courseStaffRole, capabilities: staffCapabilities)
    Roling.grant (user: claimer, context: Hosting.forum (), role)
```

**Notes**: As in v5, with the long `where` wrapped inside its parentheses.
**Warnings: none.** **Would fault:** `grant`'s `RoleNotFound` and
`GrantAlreadyExists`.

### R15. DroppedStaffSeatRevokesCourseStaff

When a staff seat is dropped, take the course-staff role away from its holder
if they hold it.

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
  where kind = Staff
  role = Roling.getRoleByName (name: courseStaffRole)
  where role in Roling.getRoles (user: holder, context: Hosting.forum ())
  then Roling.revoke (user: holder, context: Hosting.forum (), role)
```

**Notes**: As in v5. **Warnings: none.** **Would fault:** `GrantNotFound`.

### R16. LeftMemberReleasesOpenTasks

When a member leaves a task list, release every open task in that list
assigned to them.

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
  t = Tasking.getTask (task, at: now)
  where t.assignee = user and t.state = Open
  then Tasking.release (task, at: now)
```

**Notes**: As in v5. **Warnings: none.** **Would fault:** `TaskCanceled`
(the task is open); `TaskNotFound` is now a membership fault (M5).

---

## Requests

**Parity.** Every answer of every request matches the original for every
input a Commons client sends, with three exceptions, each named in its
request's Notes:

- **Q5:** a post with no rendered text. The original's answer for it was
  undetermined (a broken promise); v6 answers `NotFound`.
- **Q7:** matches only if Rostering gains a query that looks up a seat by its
  identity. Commons has none.
- **Q9:** a post with no conversation node. The original gave no answer (the
  request timed out); v6 answers `NotFound`.

The one difference all requests share is (M4): a malformed identity, or one
of the wrong kind, is rejected at decode instead of reading as unknown. The
original's guard also ended an expired session on every request; here only a
request written as in R12 does. That is a difference in writes, not answers.
No request draws a section-9 warning; every client identity passed to an
action is looked up first (M2).

### Q1. SetDisplayName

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
request setDisplayName (session, displayName) at "/profiles/setDisplayName"
  user = activeUser (session) otherwise Unauthorized
  Profiling.setDisplayName (user, displayName)
  answer (user)
```

**Notes**: **Answers match:** an unknown or expired token gives
`Unauthorized`, a missing profile gives `ProfileNotFound` (the action's
refusal, let through), and success gives `{ user }`. `user` comes from a
lookup, not from the client.

### Q2. TrashItem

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
request trashItem (session, item) at "/trash/trash"
  user = activeUser (session) otherwise Unauthorized
  check mayModerate (user) otherwise Forbidden
  check exists Posting.getPost (post: item) otherwise NotFound
  Trashing.trash (item, by: user, at: now)
  answer (item)
```

**Notes**: **Answers match**, in the original's precedence: a non-moderator
gets `Forbidden` whether or not the post exists; a moderator asking about a
missing post gets `NotFound`; `ItemAlreadyTrashed` is let through. The
existence check is back as a line of the body, after the permission check, so
nothing is revealed to a non-moderator (v5 answered `NotFound` first). It is
also the lookup that keeps `Trashing.trash (item, ...)` free of the warning
(M2).

### Q3. CreateThread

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
request createThread (session, content) at "/threads/create"
  user = activeUser (session) otherwise Unauthorized
  post = Posting.create (author: user, content, at: now)
  (conversation, node) = Conversing.start (item: post, at: now)
  answer (post, conversation, node)
```

**Notes**: **Answers match.** No client identities. If `Conversing.start`
refused (it cannot, for a new post), both versions would answer its code, but
the original kept the new post and v6 rolls it back: a difference in writes
only.

### Q4. ReplyToThread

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
request replyToThread (session, parent, content) at "/threads/reply"
  user = activeUser (session) otherwise Unauthorized
  conversation = Conversing.getConversation (node: parent) otherwise ParentNodeNotFound
  check not Locking.isLocked (target: conversation) otherwise Forbidden
  post = Posting.create (author: user, content, at: now)
  node = Conversing.reply (item: post, parent, at: now)
  answer (post, node)
```

**Notes**: **Answers match:** an unknown parent gives `ParentNodeNotFound`
again (v5 answered `NotFound` at decode), a locked conversation gives
`Forbidden`, and success gives `{ post, node }`. The `getConversation` line is
also the lookup of `parent` that `Conversing.reply` needs (M2).

### Q5. GetPost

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
request getPost (post) at "/posts/get"
  check intact (item: post) otherwise NotFound
  found = thePost (post) otherwise NotFound
  answer (post: found)

view thePost (post) : optional (author, content, createdAt, editedAt, rendered)
  p = Posting.getPost (post)
  include author, content, createdAt, editedAt from p
  rendered = Formatting.getRendered (target: post)
```

**Notes**: **Answers match**, with one exception. A trashed post and a missing
post both give `NotFound` (a missing post is "intact", since it is not
trashed, and then `thePost` finds nothing), and a readable post gives
`{ post: {...} }`. **Exception:** a post with no rendered text gives
`NotFound`. The original former promised exactly one row and joined
`_getRendered` without `whether`, so what it answered then is undetermined. It
does not happen in Commons, where creating or editing a post always sets its
rendering (R1). No action is called, so no lookup is required.

### Q6. AcceptInvitation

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
request acceptInvitation (invitation, temporaryPassword, username, password,
                          displayName) at "/auth/accept-invitation"
  check exists Inviting.getAvailable (invitation, credential: temporaryPassword) otherwise InvitationInvalid
  email = Inviting.verify (invitation, credential: temporaryPassword, channel: "email").address
  user = Authenticating.register (username, password, email)
  Profiling.createProfile (user, displayName, email)
  Inviting.claim (invitation, credential: temporaryPassword, user)
  answer (user)
```

**Notes**: **Answers match.** An unknown invitation, a wrong credential, and
an already claimed invitation all give `InvitationInvalid`, as Inviting
intends: `getAvailable` answers only an unclaimed invitation whose credential
matches, so the lookup reveals nothing more than `verify` does. A channel
other than email is still refused by `verify` with `InvitationInvalid`.
`UsernameTaken`, the other `register` refusals, and `ProfileAlreadyExists`
are let through, as before. The new line is the lookup the warning asks for
(M2); without it, an unknown invitation would fault at `verify`.
**Expresses badly:** the new `check` is 108 characters and cannot wrap: its
parentheses close before `otherwise`, and only `and` and `or` may start a
continuation line. Difference in writes only: if `createProfile` or
`claim` refuses, the original kept the new account (auth.md); v6 rolls it
back.

### Q7. DropSeat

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
request dropSeat (session, seat) at "/roster/drop"
  user = activeUser (session) otherwise Unauthorized
  Roling.requireCapability (user, context: Hosting.forum (), capability: "roster:manage")
  check exists Rostering.getSeat (seat) otherwise SeatNotFound
  Rostering.dropSeat (seat)
  answer (seat)
```

**Notes**: **Answers match, given one new query.** `requireCapability`
answers `Forbidden` first, as before; an unknown seat then gives
`SeatNotFound`; a seat that is not active gives `SeatNotActive` (the action's
refusal, let through). **Concept change:** Commons' Rostering has no query
that looks a seat up by its identity (`_getSeatByUser` and
`_getSeatByExternalKey` look it up by other keys), so I assumed
`getSeat (seat) : optional (...)`. Without it, v6 cannot look the seat up
before `dropSeat`: the build warns, and an unknown seat is a fault at the call
(an internal error), not `SeatNotFound`. The same holds for every Commons
action whose concept has no by-identity query.

### Q8. RegisterInitialAdmin

One-time setup: with the right setup secret and no accounts yet, create the
first account and its profile.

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
request registerInitialAdmin (setupSecret, username, password, displayName,
                              email) at "/setup/register-admin"
  check setupSecretMatches (secret: setupSecret) otherwise Unauthorized
  check Authenticating.getUserCount () = 0 otherwise Conflict
  user = Authenticating.register (username, password, email)
  Profiling.createProfile (user, displayName, email)
  answer (user)
```

**Notes**: **Answers match:** a wrong secret gives `Unauthorized`, an existing
account gives `Conflict`, and `register`'s refusals are let through. No
identity inputs.

### Q9. DeletePost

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
request deletePost (session, post) at "/posts/delete"
  user = activeUser (session) otherwise Unauthorized
  existing = Posting.getPost (post) otherwise PostNotFound
  check intact (item: post) otherwise NotFound
  check existing.author = user otherwise Forbidden
  node = Conversing.getNodeByItem (item: post) otherwise NotFound
  check not Conversing.hasChildren (node) otherwise PostHasReplies
  Posting.delete (post)
  answer (post)
```

**Notes**: **Answers match**, with one exception. `PostNotFound` is reachable
again (v5 answered `NotFound` at decode), then `NotFound` for a trashed post,
`Forbidden` for another author's, and `PostHasReplies`, in the original's
order. The `existing` line is also the lookup `Posting.delete` needs (M2).
**Exception:** a post with no conversation node (a submission artifact)
matched no original branch, so the request timed out; v6 must answer, and
answers `NotFound`.

### Q10. Latest (submissions)

A student reads their own latest submission for an assignment; staff who may
view all submissions can read anyone's; a missing submission answers `null`.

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
request latestSubmission (session, assignment, submitter) at "/submissions/latest"
  user = activeUser (session) otherwise Unauthorized
  check Rostering.isActiveStudent (user: submitter) otherwise NotFound
  check user = submitter or mayViewAllSubmissions (user) otherwise NotFound
  latest = Submitting.getLatest (assignment, submitter) otherwise none
  answer (submission: latest)

view mayViewAllSubmissions (user)
  where Roling.hasCapability (user, context: Hosting.forum (),
                              capability: "submissions:view-all")
```

**Notes**: **Answers match:** an inactive or unknown submitter gives
`NotFound`, another student's submission without the capability gives
`NotFound`, and a missing submission, or an unknown assignment, gives
`{ submission: null }`, as the original did (v5 answered `NotFound` for the
unknown assignment). The original's `latest-hidden` and `latest-missing`
branches could both match; both answered `NOT_FOUND`, and here the first
failing check answers it once. No action is called, so no lookup is
required.

---

## Views

### V1. activeUser

The user signed in with this session, if the session is live.

**Before**: `access/session.ts`, lines 7–9

```ts
export const activeUser = view("the active user of (session)", ({ session }, { user }, _bindings) =>
  where(Sessioning._getUser({ session }).is({ user })),
).optional();
```


**After**

```text
view activeUser (session) : optional (user)
  user = Sessioning.getUser (session)
```

**Notes**: As in v5, with `session` a token (M3): an unknown, ended, or
expired token gives no row.

### V2. mayModerate / mayNotModerate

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
  where Roling.hasCapability (user, context: Hosting.forum (), capability: "moderate")
     or not Roling.hasCapabilityHolder (context: Hosting.forum (), capability: "administer")
```

**Notes**: As in v5. Both queries are `: (…)`, never missing, so `not` is
allowed.

### V3. otherUsersMentionedIn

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
view otherUsersMentionedIn (post) : many (user)
  author = Posting.getPost (post).author
  for each handle in Posting.getMentions (post)
  user = Authenticating.getByUsername (username: handle)
  where user != author
```

**Notes**: As in v5. Both operands of `!=` are bound, never missing.

---

## Formers (now views)

### F1. theGradebook

The whole gradebook: every grade item, and every active student (sorted by
roster name) with one cell per item holding the grade if there is one.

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
view theGradebook () : (items, learners)
  items = Itemizing.getItems ()
  learners : many (learner, rosterName, email, section, cells)
    for each s in Rostering.getActiveStudents ()
    order by s.rosterName
    learner = s.user
    include rosterName, email, section from s
    cells : many (item, grade, score, status)
      for each i in items
      item = i.item
      g = Grading.getGrade (learner, item) otherwise none
      include grade, score, status from g
```

**Notes**: As in v5, with v6's `include ... from`. That a total view's nested
`: many` fields may use `for each` is now stated, as is that `items` answers
rows named by the query's columns.

### F2. theHomeFeedByActivity (+ theThreadStatsOf)

The home feed: each readable root conversation in activity order, with its
category, tags, lock and accepted-answer state, a post summary, and thread
statistics.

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
view theHomeFeedByActivity () : many (conversation, root, item, createdAt, category, tags,
                                      locked, resolved, post, replyCount, lastActivityAt,
                                      participants)
  for each c in Conversing.getConversationsByLastActivity ()
  where intact (c.item)
  include conversation, root, item, createdAt from c
  post = thePostSummaryOf (item)
  category = Categorizing.getHome (item) otherwise none
  tags = Tagging.getTags (target: item)
  locked = Locking.isLocked (target: conversation)
  resolved = Resolving.isResolved (question: item)
  include replyCount, lastActivityAt, participants from theThreadStatsOf (conversation)

view thePostSummaryOf (item) : optional (author, content, createdAt, editedAt)
  p = Posting.getPost (post: item)
  include author, content, createdAt, editedAt from p

view publicThreadPosts (conversation) : many (node, item, author, createdAt)
  for each t in Conversing.getThread (conversation)
  where intact (t.item)
  include node, item from t
  p = Posting.getPost (post: item)
  include author, createdAt from p

view theThreadStatsOf (conversation) : (replyCount, lastActivityAt, participants)
  posts = publicThreadPosts (conversation)
  replyCount = count (for each p in posts where exists Conversing.parentOf (node: p.node))
  lastActivityAt = max (for each p in posts select p.createdAt) otherwise none
  participants = distinct (for each p in posts select p.author)
```

**Notes**: As in v5, with `include ... from`. The view call now reads as a
source (`from theThreadStatsOf (conversation)`) instead of being followed by a
second parenthesized list. `max ... otherwise none` is now required by the
draft's own wording. **Expresses badly**, as in v5: `thePostSummaryOf` and
`publicThreadPosts` name their fields in the header and again in `include`.

### F3. theTaskList

One task list: its title, its members (decoded from its name), who still
belongs, and how many tasks are open.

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
view theTaskList (list, at) : optional (list, title, members, present, openTasks)
  detail = TaskLists.getCategoryDetail (category: list)
  title = detail.description
  members : many (user, displayName)
    for each p in Profiling.getProfilesOf (users: taskListMembers (key: detail.name))
    include user, displayName from p
  present : many (user)
    for each user in TaskListMembership.getHoldersOfRoleNamed (context: list,
                                                               name: taskListMemberRole)
  openTasks = count (for each t in TaskLists.getItems (category: list)
                     where Tasking.getTask (task: t, at).state = Open)
```

**Notes**: As in v5, with `include ... from`. A stale `list` gives no row: a
view's identity inputs are checked only for kind, and the first lookup finds
nothing, which matches the original's `.optional()`.

---

## What v6 showed

v6 fixes v5's mistake. With identities checked only for kind and sessions as
tokens, every request answers as the original did, for every input a Commons
client sends. There are three exceptions: two inputs where the original's own
answer was undetermined or missing (Q5, Q9), and one where Commons lacks a
query (Q7). Permission checks again come before existence checks, so nothing
is revealed. `when started` gives the forum a natural home, and
`include ... from` reads well everywhere. What it costs is the theme of this
round: every action that takes a client's identity now needs a lookup line
first. That brings back Q2's existence check, adds a line to Q6, and needs a
new Rostering query for Q7. Meanwhile each concept's own "not found" refusal
can no longer be reached.

### 1. What v6 still cannot express, or expresses badly

1. **Looking up a client identity needs a query that may not exist** (Q7). An
   action given a non-member faults at the call, so a request must look the
   identity up first, in its owning concept, and answer its own "not found".
   Commons' Rostering has no query that finds a seat by its identity, so Q7
   needs a new `getSeat`. Without it, an unknown seat is an internal error
   instead of `SeatNotFound`. The same holds for any concept whose queries
   look members up only by other keys. *Suggestion:* generate a membership
   query for every owned set (`Rostering.seat (seat) : optional`), so a
   request can always write `check exists ... otherwise SeatNotFound` without
   changing the concept.
2. **Concepts' own "not found" refusals become dead** (`POST_NOT_FOUND` on
   `Posting.delete`, `SEAT_NOT_FOUND` on `dropSeat`, `ASSIGNMENT_NOT_FOUND`,
   `TASK_NOT_FOUND`, `NODE_NOT_FOUND`, and others). A composition that looks
   up first never reaches them, and one that does not faults before the
   concept is called. They still appear in the concept specs and in the
   refusal lists students read. *Suggestion:* have the build flag a declared
   refusal that only a non-member could trigger, and drop such refusals from
   the concept specs. Or, the reverse: let a non-member at the call raise the
   concept's declared not-found refusal when it has one, which would make
   Q2's, Q7's, and Q9's lookup lines unnecessary.
3. **A line cannot continue onto `otherwise`** (Q6: a 108-character `check`).
   The call's parentheses close before `otherwise`, and only `and` and `or`
   may start a continuation line. *Suggestion:* let a line also continue onto
   `otherwise` and `on`.
4. **A step that many requests share** (R12): ending an expired session at
   once is still three identical lines in each request that wants it.
   *Suggestion:* as before, a named prologue, or leave it to a timer.
5. **A concept-owned identity used like a constant**: `Hosting.forum ()` at
   ten call sites (R3, R14, R15, Q7, Q10, V2). *Suggestion:* as before, allow
   `constant forum = Hosting.forum ()` for a never-missing query without
   inputs.
6. **Named `include`s repeat the header** (`thePost`, `thePostSummaryOf`,
   `publicThreadPosts`): the fields are named in the header and again before
   `from`. *Suggestion:* when an `include` fills every header field the body
   does not bind, allow `include from p`.
7. **The stale-head warning on R3** is still a false alarm (the two heads
   exclude each other).
8. **Classification values on `String` fields** (R13, R14, R15, R16, F3):
   still a concept change.

### 2. Rules in v6 that are still ambiguous

- "Passing a client's identity to an action without looking it up first draws
  a build warning" (section 5). Not said: what counts as looking it up. I read
  a lookup in the concept that owns the identity, earlier on the same path
  (M2). Open cases: Q2 looks the item up in Posting and passes it to Trashing;
  Q5's `check intact (item: post)` queries Trashing, not Posting; Q4's
  `Conversing.getConversation (node: parent)` proves membership only because
  every node has a conversation; and it is unclear whether a lookup inside a
  view that the request calls counts.
- "An identity input is checked for its kind when the request is decoded (a
  user's identity sent where a post is expected is rejected)" (section 5). Not
  said: which code a malformed or wrong-kind identity answers (M4). The
  original treated such input as unknown (`POST_NOT_FOUND`, `NOT_FOUND`), so
  this is the one answer no request can promise to match.
- "at the call, a non-member is a fault" (section 5). Not said whether this
  also holds for identities that come from triggers and lookups in reactions
  (I read yes, M5), and so whether the concept's own not-found refusals are
  meant to be unreachable (gap 2).
- "`when started` is a trigger for the startup flow, which runs on every start
  before any request" (section 4). Not said: whether a fault in the startup
  flow stops the application from starting (I read yes, as SSF's startup rule
  rolls back); how `when started` reactions order with a concept's own
  starting values; and whether `started` can be one of several triggers in
  `when A or B`.
- "A session is a value (a token), not an identity" (section 5). This is a
  rule about Sessioning's design as much as about the language. I read that
  Commons' Sessioning keeps its queries with a token in place of the identity
  (M3); what `isExpired` answers for an unknown token is the concept's
  business (Commons answers `false`).
- "A comparison with a maybe-missing operand counts as maybe-missing itself"
  (section 3). I read that only `not`, `!=`, and ordering are then
  restricted, so `t.assignee = user and t.state = Open` (R16) and
  `audience = Everyone or (... student.section in targets)` (R13) stay valid
  as written. The draft's list says so only by omission.
- View inputs. Section 7 says "Inputs take types as request inputs do". I
  read that a view's identity inputs, too, are checked for kind only, so F3's
  stale `list` gives no row. Not said outright.

### 3. Where v6 reads worse than v5

- **Lookup lines before actions.** Q2 gets its existence check back, Q6 adds
  a 108-character `check`, and Q7 adds a line and needs a new Rostering
  query. In v5, decode-time checks made these lines unnecessary, though at
  the price of wrong answers. Every line added here is one the original also
  had in some form, so the text is longer but means what the original meant.
- **More declarations for the forum.** Hosting now needs an action
  (`ensureForum`) and a startup reaction. In v5 the concept's
  implementation created the forum. The v6 form is clearer about when the
  forum comes to exist, and six lines longer.
- **Wrapped lines** (R14, Q10): the forum's identity makes two calls long
  enough to wrap.
- Everything else reads the same as v5 or better: `include ... from` instead
  of two parenthesized lists in a row, and correct answers throughout.

### 4. Line counts

Counted as lines inside code blocks, continuation lines included: Before is
the quoted TypeScript (helpers included); After leaves out blank lines and
`--` comments.

| Group | Before | v1 | v2 | v3 / v4 | v5 | v6 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Reactions R1–R16 | 240 | 127 | 122 | 119 | 124 | 125 |
| Requests Q1–Q10 | 233 | 65 | 67 | 67 | 64 | 69 |
| Views V1–V3 | 29 | 12 | 11 | 10 | 10 | 10 |
| Formers F1–F3 | 130 | 57 | 57 | 52 | 49 | 49 |
| Shared declarations | — | 12 | 16 | 16 | 15 | 15 |
| Hosting, application lines, startup | — | — | — | — | 19 | 25 |
| **Total** | **632** | **273** | **273** | **264** | **281** | **293** |

Without the parity additions (R12's explicit request, 7 lines; Hosting with
its application lines and startup reaction, 25), v6 is 261 lines. The five
extra request lines over v5 are the lookups and wraps above.
