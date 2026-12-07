# Commons compositions in language v5

The 32 Commons examples from `commons-before-after.md`, rewritten in the
composition language draft v5 (`language-v5.md`). Each example has: what it
does, **Before** (copied unchanged from `commons-before-after.md`), **After**
(language v5), and **Notes**. For reactions, the Notes include section 9's
build warnings and the refusals that would be faults (section 6). "v4" means
`language-v3-examples.md` read under draft v4, which changed rules but not the
text of the examples.

This round also answers three parity points from the board's review: R4 keeps
the requirement that a subscriber has an account; a new concept, Hosting, owns
the forum as an identity so Roling's context type-checks (see "Shared
declarations"); R12 shows a request that ends an expired session at once with
`commit error`.

## Conventions and readings

Conventions, as before:

- Queries drop the `_` prefix and keep their Commons names
  (`_getPost` becomes `Posting.getPost`).
- Error codes are UpperCamel (`NOT_FOUND` becomes `NotFound`).
- String literals become UpperCamel values only where the concept has a fixed
  set: Assigning's audience (`Everyone`, `Targets`), Rostering's seat kind
  (`Staff`), Tasking's state (`Open`). Notification kinds, the invitation
  channel, capabilities, and role names stay strings.
- Requests keep the Commons path with `at`. Request inputs are not typed by
  hand: every one is used in a call, so its type is inferred.

Readings I chose; the Notes refer to them as (L1), (L2), and so on.

- **(L1) Siblings are app-wide**, as v4 said. For each reaction I checked every
  Commons `when` reaction on its trigger: `Trashing.purge` has ten,
  `Conversing.reply` four, `Posting.edit` and `Posting.create` three and two,
  `Authenticating.authenticate` two, `Assigning.publish` and
  `Rostering.claimSeat` two each; the rest have none. "Reads" means lookups in
  a body (or a head, for the stale-head check); an action call is not a read.
- **(L2) The tests-only check counts real changes.** Section 9: "two sibling
  bodies writing the same field of the same member ... is a fault there." I
  read "writing" as changing a stored value, so a second, idempotent clear of
  something already cleared is not a write. If the check counted calls
  instead, Commons' duplicate purge clears (R8) would fault in tests.
- **(L3) Every identity input is checked when the request is decoded**, typed
  or inferred. This changes several answers (see "Requests" below).
- **(L4) A nested field is its own small view.** A `: (fields)` view must be
  total, but a `: many` field nested in it may use `for each` (F1), as the
  draft's own `gradebook` cells do inside a `: many` view.
- **(L5) Aggregates that may be missing need `otherwise none`** in a total
  view, as the draft's `threadStats` writes `max (...) otherwise none` (F2).
- **(L6) A refusal listed as "would fault"** is one a reaction calls without a
  handler. Unless the Notes say otherwise, each is ruled out by the head or an
  `if`, so a fault there means a broken assumption, which is the point.

## Shared declarations

Constants, computations, one view, and the new concept that owns the forum.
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
`Conversing.Conversation` (`design/application.md`), yet passes the string
`"forum"` as the context of every course-wide role and capability check, and
Pinning's scope is "the forum or a conversation" too. With identity-only
parameters, a string is not a conversation, so this no longer type-checks. A
small concept owns the forum as an identity:

```text
-- Hosting.concept (new)

concept Hosting

purpose
  Give the whole forum an identity, so that roles and pins can apply to the
  forum or to one conversation alike.

principle
  When Commons starts, Hosting holds its one forum. Staff hold their roles in
  that forum; checking a capability "in the forum" passes the forum's
  identity, as checking it in a conversation passes that conversation's.

state
  a set of Forums

  a Home with
    a Forum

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
```

`Home` is a plain singleton, exactly one after startup. Hosting's
implementation creates the one forum and its `Home` as its starting value,
since SSF lets a concept supply a singleton's first value itself
(`ssf/06-singletons.md`). `Hosting.forum ()` is a `one` query that is never
missing, so it may be passed straight as an argument:
`Roling.hasCapability (user, context: Hosting.forum (), capability: "moderate")`.
The constant `forum = "forum"` of earlier rounds is gone. The task-list
instance keeps its own context, a task list (`Roling as TaskListMembership`,
in the application file's `as` form).

---

## Reactions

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

**Notes**: As in v4. **Warnings: none** (its sibling `RecordRevisionOnCreate`
writes Revising; no body reads). **Would fault: none** (neither action
refuses).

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

**Notes**: As in v4. Change in meaning: in v4, `ItemAlreadyRegistered` would
have failed the flow and been answered by `/threads/reply` (Commons' wire type
lists it too); now it is a fault, and it leaves that request's client error
codes. **Warnings: none.** **Would fault:**
`ItemAlreadyRegistered` (only placement registers, and a reply refuses an
item already placed).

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

**Notes**: As in v4, with the forum's identity for the context. One reaction
replaces `BootstrapAdminOnRegister` and `BootstrapAdminOnLogin`.
**Warning, on `authenticate` (stale head):** its head reads Roling, its body
acts on Roling, and the sibling `RepairInitialAdminRosterBootstrapOnLogin`
writes Roling. The two heads exclude each other (that one needs a user who
already holds `administer`, this one needs nobody to hold it), so the warning
is a false alarm; it was also given under v4. **Would fault:** `grant`'s
`RoleNotFound` (the role was just ensured) and `GrantAlreadyExists` (nobody
holds `administer`, so nobody holds this role).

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

**Notes**: **Parity restored (board, Astra).** The subscriber's username is
now bound in the head, so a subscriber with no account leaves the case out,
as the original's `isNotMentionedIn` did. v1 through v4 notified such a
subscriber, through `not isMentionedIn (...)`. The helper view is gone: its
two lines are now head lines, which also makes the account requirement
visible. Every value compared with `!=` is bound in the head, so none can be
missing, and the new rule (no `!=` on a maybe-missing value) is met without
`no x or`. `Posting.isMentioned` is a `one` query, so `not` on it is allowed.

**Warnings: none.** Its siblings `ReplyNotifiesParentAuthor` and
`ReplyMentionsNotify` also write Notifying, but v5 does not warn on
write/write. Its head reads Posting, Conversing, Subscribing, and
Authenticating, which no sibling writes. In tests, the runtime check sees
three reactions adding *different* notifications, so no shared field (L2).
**Would fault: none** (`notify` refuses nothing).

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

**Notes**: As in v4. **Warnings: none.** Its head reads Notifying and its body
writes Notifying, but no sibling on `Posting.edit` writes Notifying. Each
case's head was read before any body ran, so a post that mentions the same
user twice could notify them twice. `otherUsersMentionedIn` yields one row per
mention, and `getMentions` returns handles, which are probably distinct. The
original had the same behavior. **Would fault: none.**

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

**Notes**: As in v4, now with delivery stated: the pending run is recorded in
the notification's commit, so a crash loses no mail and none is queued twice.
Its failure is logged and never reaches the request. Several notifications
in one flow queue their mails in the order of the `notify` calls. `at` is
the trigger's instant (passed explicitly; `now` would be the later flow's).
**Warnings: none** (no sibling). **Would fault:** `MailRecipientInvalid`.
The fault happens in the `after` flow, so it is logged and the notification
stays. Authenticating validates email addresses at registration, so this is
a broken assumption, not an expected outcome. If invalid addresses were
expected, `on MailRecipientInvalid: ignore` would say so.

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

**Notes**: As in v4. `context: list` passes a `TaskLists.Category`, which is
what `TaskListMembership`'s context is bound to. **Warnings: none** (no
siblings). **Would fault:** `ensureGrant`'s `RoleNotFound` (the role was
found in the head).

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

**Notes**: As in v4, with `if let`. The delete stays last; placed first, it
would draw the step warning, because R9 (set off by the delete) writes
Conversing before `rootConversationOf` reads it. The `else if let` branch
reads Conversing on the other path from the delete, so it draws no step
warning ("on the same path").

**Warnings: none.** No sibling on `Trashing.purge` writes Conversing,
Locking, or Posting, the concepts this body reads. **Flow tree, duplicate
calls:** through R9, this body clears Bookmarking, Pinning, Reacting, and
Tagging, which `PurgeClearsBookmarks`, `PurgeClearsPins`,
`PurgeClearsReactions`, and `PurgeClearsTags` also clear on the same item.
v5 reports these in the flow tree, not as warnings. Under (L2) the second
clear changes nothing, so the tests-only check does not fault; if it counted
calls, it would. **Would fault:** `Locking.unlock`'s `TargetNotLocked` (twice,
each under an `isLocked` test), `Posting.delete`'s `PostNotFound` (under
`exists`), `Conversing.remove`'s `NodeNotFound` and `NodeHasChildren` (under
`if let ... where`).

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

**Notes**: As in v4, with `if let`. **Warnings: none** (no sibling on
`Posting.delete`; the eight clears set nothing off). **Would fault:**
`Conversing.remove`'s `NodeNotFound` and `NodeHasChildren`, both ruled out by
the `if let ... where`.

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

**Notes**: As in v4. The `for each` list is read once, before its first
step (v5 now says so), so clearing a resolution inside the loop does not
change which questions are visited. `question != item`: both are present, so
`!=` is allowed. **Warnings: none.** **Would fault:** `Resolving.clear`'s
`ResolutionNotFound` (both calls are guarded by a read of the resolution).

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

**Notes**: As in v4. Its head reads Conversing, which R8 writes through R9.
The stale-head check fires only when the body acts on the concept the head
read, and this body acts on Subscribing, so **warnings: none**. **Would
fault: none.**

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

**Notes**: The guard is gone, as v5 section 10 says. **Board request
(Astra): the explicit expired-session branch.** `commit error` keeps the
`Sessioning.end` write and answers `Unauthorized`, which is the original's
`expired-session` branch. `fail Unauthorized` would roll the end back. Shown
on Q1's request. Costs and changes:

- **Three lines per request.** There is no shared prologue or guard form, so
  each request that wants it repeats the `if` block (147 Commons endpoints
  read a session).
- **Two clocks.** The branch uses `now`, while `activeUser` (V1) calls
  `Sessioning.getUser` without `at`, which uses the concept's own clock.
  Near the expiry instant, the branch may pass and `activeUser` still find
  nothing, which answers `Unauthorized` without ending the session. Passing
  `at: now` to `getUser` in V1 would remove the gap.
- **Unknown sessions answer `NotFound`, not `Unauthorized`.** `session` is a
  Sessioning identity, so it is checked when the request is decoded (L3). An
  ended or invented session answers `NotFound` before the body runs. The
  original answered `UNAUTHORIZED`, and Commons' client relies on that to send
  people to sign in. This affects every request with a session. The repo's
  own `concepts/examples/Sessioning.concept` avoids it: it takes a `Token`
  (a unique value), not the session's identity, so an unknown token reads as
  none. Commons' Sessioning would need the same change.
- `Sessioning.end`'s `SessionNotFound` cannot happen here (the session passed
  the decode check); in a request it would be answered.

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

**Notes**: As in v4. `student.section` may be missing; `in` with a missing
value is false, which is allowed. `ignore` is allowed because the call's
output (`release`) is not used. **Warnings: none** (its sibling
`PublishedAcceptingAssignmentGetsGradeItem` writes Itemizing). **Would
fault:** `AssignmentNotFound` and `AssignmentNotPublished` (the assignment was
just published).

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
  where not Roling.holdsRoleNamed (user: claimer, context: Hosting.forum (), name: courseStaffRole)
  then
    role = Roling.ensureRole (name: courseStaffRole, capabilities: staffCapabilities)
    Roling.grant (user: claimer, context: Hosting.forum (), role)
```

**Notes**: As in v4, with the forum's identity. **Warnings: none** (its
sibling `ClaimedStudentSeatReceivesPublished` writes Assigning). **Would
fault:** `grant`'s `RoleNotFound` and `GrantAlreadyExists` (role just ensured;
not held, checked in the head).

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

**Notes**: As in v4, with the forum's identity. **Warnings: none.** **Would
fault:** `revoke`'s `GrantNotFound` (the role is among the holder's roles).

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

**Notes**: As in v4. `t.assignee` may be missing; `=` with a missing value is
false. **Warnings: none.** **Would fault:** `release`'s `TaskNotFound` and
`TaskCanceled` (the task is open).

---

## Requests

**Identity inputs change several answers.** v5 checks every identity input
when the request is decoded (L3, decided). An unknown or deleted identity
answers `NotFound` before the first line, so:

| Request | Input | Original answer | v5 answer |
| --- | --- | --- | --- |
| all with `session` | unknown or ended session | `UNAUTHORIZED` | `NotFound` |
| Q2 trashItem | missing item, non-moderator | `FORBIDDEN` | `NotFound` |
| Q4 replyToThread | unknown parent node | `PARENT_NODE_NOT_FOUND` | `NotFound` |
| Q6 acceptInvitation | unknown invitation | `INVITATION_INVALID` | `NotFound` |
| Q7 dropSeat | unknown seat | `SEAT_NOT_FOUND` (or `FORBIDDEN` for non-staff) | `NotFound` |
| Q9 deletePost | missing post | `POST_NOT_FOUND` | `NotFound` |
| Q10 latestSubmission | unknown assignment | `submission: null` | `NotFound` |

None of these can be kept: there is no way to say which code a failed decode
check answers. No request here draws a section-9 warning: no step reads a
concept that an earlier step's reactions write.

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

**Notes**: As in v4. R12 shows this request with an expired-session branch.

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
  Trashing.trash (item, by: user, at: now)
  answer (item)
```

**Notes**: The existence check is gone: `item` is a post identity, so a
missing post answers `NotFound` at decode. Change: a non-moderator asking
about a missing post now gets `NotFound` instead of `Forbidden`, which tells
anyone whether a post identity exists.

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

**Notes**: As in v4. `Posting.create` sets off R1 and
`RecordRevisionOnCreate`, which write Formatting, Linking, and Revising;
`Conversing.start` is a call, not a read, so no step warning.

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

**Notes**: As in v4, but `ParentNodeNotFound` can no longer be answered: an
unknown `parent` answers `NotFound` at decode, and every node has a
conversation. The `otherwise` stays because `getConversation` is optional.
The flow tree no longer lists `ItemAlreadyRegistered` (R2 now faults) among
this request's error codes.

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
  include p (author, content, createdAt, editedAt)
  rendered = Formatting.getRendered (target: post)
```

**Notes**: A `: (fields)` view must now be total, and this one has two
lookups, so `thePost` is `optional`. The request binds it with
`otherwise NotFound`, so the answer type stays non-null. `readable` is gone:
existence is checked at decode, so only `intact` is left. Change: a post with
no rendered text answers `NotFound` instead of the former's broken-promise
fault. `include p` must name its four fields, which the header already
names.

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
  email = Inviting.verify (invitation, credential: temporaryPassword, channel: "email").address
  user = Authenticating.register (username, password, email)
  Profiling.createProfile (user, displayName, email)
  Inviting.claim (invitation, credential: temporaryPassword, user)
  answer (user)
```

**Notes**: Same text as v4. **Change with a security cost:** an unknown
invitation now answers `NotFound` at decode, while a known one with a wrong
credential answers `InvitationInvalid`. Inviting deliberately answers both
with `INVITATION_INVALID` ("That invitation is not valid"), so that a caller
cannot learn which invitation identities exist. The decode check reveals it.
`register` sets off R3 (writes Roling); no later step reads Roling.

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
  Rostering.dropSeat (seat)
  answer (seat)
```

**Notes**: As in v4, with the forum's identity. An unknown seat answers
`NotFound` at decode, before the permission check, so a non-staff caller
learns whether a seat exists (the original answered `FORBIDDEN` first).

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

**Notes**: As in v4. No identity inputs.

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
  check intact (item: post) otherwise NotFound
  check Posting.getPost (post).author = user otherwise Forbidden
  node = Conversing.getNodeByItem (item: post) otherwise NotFound
  check not Conversing.hasChildren (node) otherwise PostHasReplies
  Posting.delete (post)
  answer (post)
```

**Notes**: One line shorter: `existing = ... otherwise PostNotFound` could
never fire, since the post is checked at decode, so the author test reads the
post inline (a missing value makes `=` false). Change: a missing post answers
`NotFound`, not `PostNotFound`. The node-less post still answers `NotFound`
(the original timed out). `Posting.delete` sets off R9, and nothing reads
after it.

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
  where Roling.hasCapability (user, context: Hosting.forum (), capability: "submissions:view-all")
```

**Notes**: As in v4, with the forum's identity. Change: an unknown assignment
answers `NotFound` at decode; the original answered `submission: null`.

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

**Notes**: As in v4. See R12 on the clock and on unknown sessions.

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

**Notes**: As in v4, with the forum's identity. Both queries are `one`, never
missing, so `not` is allowed.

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

**Notes**: As in v4. Both sides of `!=` are bound in the body, so neither can
be missing: the rule that forbids `!=` on a maybe-missing value is met by
construction.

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
    include s (rosterName, email, section)
    cells : many (item, grade, score, status)
      for each i in items
      item = i.item
      g = Grading.getGrade (learner, item) otherwise none
      include g (grade, score, status)
```

**Notes**: As in v4, with named `include`s. `theGradebook` is a total
`: (fields)` view: its own body has no `for each`, `where`, or bare lookup;
the nested `: many` fields have their own (L4). `items` answers rows
`{item, label, maxPoints}`, the query's column names.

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
  include c (conversation, root, item, createdAt)
  post = thePostSummaryOf (item)
  category = Categorizing.getHome (item) otherwise none
  tags = Tagging.getTags (target: item)
  locked = Locking.isLocked (target: conversation)
  resolved = Resolving.isResolved (question: item)
  include theThreadStatsOf (conversation) (replyCount, lastActivityAt, participants)

view thePostSummaryOf (item) : optional (author, content, createdAt, editedAt)
  p = Posting.getPost (post: item)
  include p (author, content, createdAt, editedAt)

view publicThreadPosts (conversation) : many (node, item, author, createdAt)
  for each t in Conversing.getThread (conversation)
  where intact (t.item)
  include t (node, item)
  p = Posting.getPost (post: item)
  include p (author, createdAt)

view theThreadStatsOf (conversation) : (replyCount, lastActivityAt, participants)
  posts = publicThreadPosts (conversation)
  replyCount = count (for each p in posts where exists Conversing.parentOf (node: p.node))
  lastActivityAt = max (for each p in posts select p.createdAt) otherwise none
  participants = distinct (for each p in posts select p.author)
```

**Notes**: `include c (conversation, root, item, createdAt)` now works: naming
the fields leaves the query's own `lastActivityAt` out, so the four
hand-written bindings of v2–v4 are gone. `intact (c.item)` passes the field
to the part `item`, as v5 now allows. `theThreadStatsOf` stays total: its one
maybe-missing value, `max` of a thread with no public posts, takes
`otherwise none` (L5). **Expresses badly**: `thePostSummaryOf` and
`publicThreadPosts` name their fields twice, in the header and in `include`.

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
    include p (user, displayName)
  present : many (user)
    for each user in TaskListMembership.getHoldersOfRoleNamed (context: list,
                                                               name: taskListMemberRole)
  openTasks = count (for each t in TaskLists.getItems (category: list)
                     where Tasking.getTask (task: t, at).state = Open)
```

**Notes**: As in v4, with named `include`. v5 now states that `present`
answers `[{"user": …}]`. A missing task makes `= Open` false, so it is not
counted. `list` is an identity input of a view; whether views check
membership as requests do is not said (a stale `list` gives no row here,
which is the original's `.optional()`).

---

## What v5 showed

The missing-value rules hold up. No example needed `no x or ...`, because
every `!=` compares names bound in a head, where a missing value already
leaves the case out. R4 is back to parity through the same move. Refusals in
reactions read better as faults: every reaction's Notes can say which
refusals it assumes away, and none leak into client error codes. `if let`,
named `include`, `commit error`, and the `after` delivery rule each fit their
example without strain. The real new problem is the decode check on identity
inputs. It is decided, but it changes answers in eight of the ten requests,
including `Unauthorized` becoming `NotFound` for every request with a
session, and in two places it tells a caller what exists before checking
whether they may know.

### 1. What v5 still cannot express, or expresses badly

1. **What a failed identity check answers** (every request with a session;
   Q2, Q4, Q6, Q7, Q9, Q10). An unknown identity always answers `NotFound`,
   before the first line. So Commons loses `Unauthorized` for unknown or
   ended sessions (its client signs people out on that code), plus
   `PostNotFound`, `ParentNodeNotFound`, `SeatNotFound`, and `null` for an
   unknown assignment. Because the check runs before the body, it also answers
   before permission and credential checks. A non-moderator learns whether a
   post exists (Q2), a non-staff caller whether a seat exists (Q7), and anyone
   whether an invitation exists (Q6), which Inviting's single
   `InvitationInvalid` was designed to hide. *Suggestion:* let the header say
   what a failed check answers, `(session otherwise Unauthorized, post
   otherwise PostNotFound)`. Also let sessions be named by a token value, as
   the repo's own `Sessioning.concept` does, so an unknown token reads as
   none.
2. **A step that many requests share** (R12). Ending an expired session at
   once costs three identical lines in every request that wants it (147
   Commons endpoints read a session), and there is no form to write them once.
   *Suggestion:* a named prologue that requests opt into, or decide that
   ending stale sessions is always a timer's job and drop the explicit
   branch from the teaching material.
3. **A concept-owned identity used as a constant** (R3, R14, R15, Q7, Q10, V2:
   eight uses). The forum is now an identity, and constants hold only
   literals, so every use writes the call `Hosting.forum ()`. *Suggestion:*
   allow `constant forum = Hosting.forum ()` for a `one` query with no
   inputs, which is fixed after startup.
4. **Startup.** The forum must exist before any request. v5 has no reaction
   to startup, so Hosting's own implementation has to create the forum, which
   SSF allows for a singleton's first value. An application that wanted to
   choose the forum's settings at deployment would need a startup trigger
   (SSF's notes speak of "a reaction to started"). *Suggestion:* `when
   started`, run in the startup flow.
5. **`not` around a comparison with a missing value** reopens Opus's M1.
   `check not (Posting.getPost (post).author = user) otherwise
   CannotFlagOwnPost` passes for a missing post: the `=` is false, so the
   `not` makes it true. The rule forbids `not` only "on a maybe-missing
   value", and the comparison's result is a present `false`. No example here
   writes this, but it is the natural way to say "not your own post".
   *Suggestion:* treat a comparison that involves a maybe-missing value as
   maybe-missing itself, so `not` on it needs the author to say what missing
   means, as `!=` does.
6. **The stale-head warning still gives a false alarm on R3**, because the two
   heads exclude each other, which the build cannot see. Silencing it means
   merging two unrelated repairs. *Suggestion:* none needed beyond printing it
   as a hint in the flow tree, which v5 does.
7. **Classification values on `String` fields** (R13, R14, R15, R16, F3):
   still a concept change, not a language one.

### 2. Rules in v5 that are still ambiguous

- "An identity input is checked for membership when the request is decoded"
  (section 5). Not said: whether inputs whose type is inferred, not written,
  are checked (I read yes, L3); whether a view's identity inputs are checked
  when a view is answered directly (F3's `list`); and in which order the
  inputs are checked, which decides the code when both the session and the
  post are unknown.
- "In tests and debug builds, the engine also checks the one case the build
  cannot see: two sibling bodies writing the same field of the same member."
  (section 9). Not said: whether "writing" means calling an action or changing
  a value (I read changing, L2); whether what a sibling sets off counts as its
  body (R8's clears reach Pinning through R9, while `PurgeClearsPins` clears
  it directly); and whether removing members from a set counts as writing a
  field. Under the strictest reading, Commons' duplicate purge clears fault
  in tests.
- "a reaction's head reads a concept that a sibling writes, and its body acts
  on that concept" (section 9). I read "acts on" as "calls an action of that
  concept", not counting what the call sets off (R3 warns; R11 does not).
- "may not be used with `!=`, `<`, `<=`, `>`, `>=`, or `not`" (section 3).
  It is unclear whether "a value that may be missing" includes a comparison
  whose operand may be missing (gap 5). By the letter it does not.
- "A `: (fields)` view is total: its body may not use `for each`, `where`, or
  a lookup without `otherwise none`" (section 7). Not said: whether a nested
  `: many` field inside such a view may use `for each` (I read yes, L4, or
  F1 could not be total); and whether `max (...)` counts as a lookup. I read
  yes (L5), following the draft's own `threadStats`, but section 3 calls it
  "missing", not a lookup.
- "On the wire, shapes keep their names: a view field declared
  `present : many (user)` answers `[{"user": …}]`" (section 3). Only declared
  nested fields are covered. A field bound to a several-column query (F1's
  `items`, F2's `tags`) presumably answers rows named by the query's columns;
  a field bound to a one-column query would answer bare values. I read it
  that way; the draft should say so.
- "as an argument to a call: not allowed unless the part is optional"
  (section 3). It applies to lookups. I read that a call that is never missing
  (`Hosting.forum ()`, a computation) may be an argument.
- "`include <row or view call> (fields)`" (section 7). With a view call that
  takes arguments, two parenthesized lists follow each other,
  `include theThreadStatsOf (conversation) (replyCount, ...)`; it reads like
  calling the result. I followed the draft's own `homeFeed`.
- "a binding that supplies the call's output another way" (section 6). No
  example needed it, so I did not test whether the binding may itself be a
  lookup, and what happens if that lookup finds nothing.

### 3. Where v5 reads worse than v4

- **Request answers.** The decode check changes eight of ten requests'
  answers, and in Q2, Q6, and Q7 it answers before the permission or
  credential check (gap 1). Under v4 every one of them matched the original.
- **`Hosting.forum ()` in every context.** Eight call sites replace a short
  constant. The type check it buys is right, but the text is longer and
  noisier.
- **Named `include`s repeat the header.** `thePostSummaryOf`, `thePost`
  (Q5), and `publicThreadPosts` now name the same fields twice, in the header
  and in `include`. v4's bare `include p` said it once. F2's feed is the
  exception: there the named `include c (...)` is shorter than v4's four
  hand bindings.
- **Q5 needs an `optional` view and a second `otherwise`.** The total-view
  rule forbids a `: (fields)` view with a lookup, so the request binds
  `found = thePost (post) otherwise NotFound` to keep a non-null answer.
- **R12** is now a three-line block per request where v4 had nothing. That is
  the price of the parity the board asked for, and it is optional.

### 4. Line counts

Counted as lines inside code blocks, continuation lines included: Before is
the quoted TypeScript (helpers included); After leaves out blank lines and
`--` comments.

| Group | Before | v1 | v2 | v3 / v4 | v5 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Reactions R1–R16 | 240 | 127 | 122 | 119 | 124 |
| Requests Q1–Q10 | 233 | 65 | 67 | 67 | 64 |
| Views V1–V3 | 29 | 12 | 11 | 10 | 10 |
| Formers F1–F3 | 130 | 57 | 57 | 52 | 49 |
| Shared declarations | — | 12 | 16 | 16 | 15 |
| Hosting concept and app lines | — | — | — | — | 19 |
| **Total** | **632** | **273** | **273** | **264** | **281** |

Without the two parity additions the board asked for (R12's explicit request,
7 lines, and Hosting with its application lines, 19), v5 is 255 lines. R4
lost its helper view (−2), Q2, Q5, and Q9 lost lines to the decode check, and
F2 gained `include c`.
