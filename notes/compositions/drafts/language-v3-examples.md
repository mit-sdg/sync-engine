# Commons compositions in language v3

The 32 Commons examples from `commons-before-after.md`, rewritten in the
composition language draft v3 (`language-v3.md`). Each example has: what it
does, **Before** (copied unchanged from `commons-before-after.md`), **After**
(language v3), and **Notes** (meaning changes, readings of the draft, gaps,
and, for reactions, the build warnings of section 9). "v1" and "v2" mean the
rewrites in `language-v1-examples.md` and `language-v2-examples.md`.

## Conventions and readings

Conventions, as before:

- Queries drop the `_` prefix and keep their Commons names
  (`_getPost` becomes `Posting.getPost`).
- Error codes are UpperCamel (`NOT_FOUND` becomes `NotFound`).
- String literals become UpperCamel values only where the concept has a fixed
  set: Assigning's audience (`Everyone`, `Targets`), Rostering's seat kind
  (`Staff`), and Tasking's state (`Open`). These concepts declare the field as
  `String` today, so each would declare a classification instead. Notification
  kinds, the invitation channel, capabilities, and role names stay strings:
  Notifying, Inviting, and Roling store whatever string the application
  passes.
- Requests take the Commons endpoint name in lowerCamel and keep the Commons
  path with `at`.

v3 settles most of v2's readings. The ones I still had to choose are below;
the Notes refer to them as (K1), (K2), and so on.

- **(K1) Section 9's warnings are app-wide.** A sibling is any `when`
  reaction on the same action anywhere in the app, so for each reaction I
  checked every Commons reaction on its trigger, not only the 32 examples. The
  ones that matter: `Trashing.purge` has ten (R8, R10, R11, and
  `PurgeClearsBookmarks`, `PurgeUnassignsCategory`,
  `PurgeClearsNotifications`, `PurgeClearsPins`, `PurgeClearsReactions`,
  `PurgeClearsRevisions`, `PurgeClearsTags`); `Conversing.reply` has four
  (R2, R4, `ReplyNotifiesParentAuthor`, `ReplyMentionsNotify`);
  `Authenticating.authenticate` has two (R3's twin and
  `RepairInitialAdminRosterBootstrapOnLogin`). I read "write" as the action
  calls of a reaction and of the `when` reactions it sets off (`after`
  reactions run in another flow, so they do not count). I read "reads" as
  the queries and views in a body; an action call is not a read of its own
  concept.
- **(K2) Two `include`s never offer the same field.** The draft does not
  say which wins, so I avoided it (F2).
- **(K3) A `for each` variable binds a header field of the same name**, as
  `student` does in the draft's `gradebook` (F3's `present`).
- **(K4) A nested field's body sees the names around it**, as the draft's
  `cells` uses `student`, **and what it binds is local to it** (F1).
- **(K5) `or` between triggers continues a line** like `or` in a
  condition (R7).
- **(K6) Requests.** No request in Q1–Q10 draws a section-9 warning: no step
  reads a concept that an earlier step's reactions write.

## Shared declarations

Constants, computations, and one view used by several examples. `activeUser`
is V1; `rootConversationOf` is with R8.

```text
constant forum = "forum"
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

The constants come from `access/capabilities.ts` and `tasks/capabilities.ts`;
the computation signatures from the generated read-back, in SSF's words
(`Flag`, `set of`). `intact` is `forum/threads.ts`, lines 18–20.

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

**Notes**: As in v2. **Warnings: none.** Its one sibling,
`RecordRevisionOnCreate`, writes only Revising.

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

**Notes**: As in v2. `ItemAlreadyRegistered` cannot happen and is left
unhandled; `/threads/reply`'s flow tree lists it. **Warnings: none.** No
sibling on `Conversing.reply` writes Tracking.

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
  where not Roling.hasCapabilityHolder (context: forum, capability: "administer")
  then
    role = Roling.ensureRole (name: adminRole, capabilities: initialAdminCapabilities)
    Roling.grant (user, context: forum, role)
```

**Notes**: As in v2. One reaction replaces `BootstrapAdminOnRegister` and
`BootstrapAdminOnLogin`. `grant`'s two refusals cannot happen.
**Warning, on `authenticate`:** `RepairInitialAdminRosterBootstrapOnLogin`
also writes Roling (`ensureRole`, then a grant). The order does not matter:
its head is read first and applies only to a user who already holds
`administer`, which this reaction's head rules out. So the warning is a false
alarm. Silencing it means merging the two into one reaction, which mixes two
different repairs.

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
  where subscriber != replyAuthor and subscriber != parentAuthor
  where not isMentionedIn (user: subscriber, post: item)
  then Notifying.notify (recipient: subscriber, kind: "followed_reply", subject: item,
                         link: item, at)

view isMentionedIn (user, post)
  username = Authenticating.getById (user).username
  where Posting.isMentioned (post, handle: username)
```

**Notes**: As in v2. `parentItem` is still bound on its own line: a lookup
may not be an argument. I also kept `replyAuthor` and `parentAuthor` as
bindings rather than writing `subscriber != Posting.getPost (post: item).author`
in the `where`, because v3 gives two answers for that line (see "What v3
showed", section 2). The edge from v1 remains: a subscriber with no account
is now notified.

**Warnings: two.** `ReplyNotifiesParentAuthor` and `ReplyMentionsNotify` are
also on `Conversing.reply` and also write Notifying. The order does not
matter: each `notify` adds its own notification, and this reaction's
exclusions (reply author, parent author, mentioned users) are computed in
its head from other concepts. Silencing the warnings means one reaction with
three `for each` blocks for three audiences, which reads worse than three
named reactions. (The flow also sets off R6 per notification, but R6 is
`after` and does not count, K1.)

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

**Notes**: As in v2. **Warnings: none.** Its siblings
(`EditedPostRefreshesDerivedContent`, `RecordRevisionOnEdit`) write
Formatting, Linking, and Revising.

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

**Notes**: As in v2, and now fully specified: the head reads the committed
state, it runs once per `notify` call, and a failure (`MailRecipientInvalid`,
or a fault while rendering) is logged with a trace id and not retried, which
is what notifications.md asks. `at` is the trigger's instant, as in the
original; `now` here would be the later flow's instant. The mail is queued in
its own transaction after the request commits. **Warnings: none** (no
sibling on `Notifying.notify`).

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

**Notes**: One reaction replaces `OpenedTaskListAdmitsItsMembers` and
`ExtendedTaskListAdmitsItsMembers`; the second trigger now wraps (K5).
`RoleNotFound` cannot happen. **Warnings: none** (no sibling on either
trigger).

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
    if conversation = rootConversationOf (item) where Locking.isLocked (target: conversation)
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
    else if node = Conversing.getNodeByItem (item) where not Conversing.hasChildren (node)
      Conversing.remove (node)

view rootConversationOf (item) : optional (conversation)
  node = Conversing.getNodeByItem (item)
  where no Conversing.parentOf (node)
  conversation = Conversing.getConversation (node)
```

**Notes**: One reaction with no nesting: `if name = ... where ...` replaces
v2's `if` inside an `if` and v2's view `leafNodeOf`. The delete stays last.
Placed first, as in the original, it would set off R9, which removes a
reply-less root's node. `rootConversationOf` would then find nothing, and
v3's step warning ("a step reads a concept that an earlier step's reactions
write") would flag it. In this order nothing reads after the delete, so no
step warning. The `if` guards make `PostNotFound` and `TargetNotLocked`
impossible.

**Warnings: four**, all through R9, which `Posting.delete` sets off and which
clears Bookmarking, Pinning, Reacting, and Tagging. Commons also clears each of
those on `Trashing.purge` directly (`PurgeClearsBookmarks`, `PurgeClearsPins`,
`PurgeClearsReactions`, `PurgeClearsTags`), so the same four concepts are
written twice in one purge. The warnings are correct: the work really is
duplicated, although clears are idempotent and refuse nothing, so the result
does not depend on order. The fix is in Commons, not in this text: drop the
four reactions, or move their clears into this body's `else` branch, the one
case R9 does not cover. No sibling body reads what this one writes (R10 reads
Resolving; R11's body reads nothing).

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
    if node = Conversing.getNodeByItem (item: post) where not Conversing.hasChildren (node)
      Conversing.remove (node)
```

**Notes**: One reaction, step for step with the original, now without a
helper view. **Warnings: none.** It has no sibling on `Posting.delete`, and
none of the eight clears sets off a reaction that writes Conversing before the
last step reads it. (R8's four warnings involve this reaction's writes, but
they are reported against R8's trigger, `Trashing.purge`.)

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

**Notes**: As in v2. **Warnings: none.** No other purge reaction writes
Resolving, either directly or through what it sets off.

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

**Notes**: Same text as v2, and it no longer depends on its name. All sibling
heads are read right after the purge, before any body runs, so this head
finds the root's node even though R8's body later deletes the post (and R9
removes the node). **Warnings: none.** R8 writes Conversing through R9, but
this reaction reads Conversing only in its head, which section 9's
body-reads rule does not cover. No other purge reaction writes Subscribing.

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
-- No reaction (section 10 drops the guard). Every request with a session starts with
--   user = activeUser (session) otherwise Unauthorized
-- and activeUser (V1) has no row for an unknown or expired session.
```

**Notes**: As in v2: v3 drops the guard on purpose. The answers stay the same
(`Sessioning._getUser` reads an expired session as absent). Until Sessioning
or a timer ends expired sessions, they stay unended. No warnings (no
reaction).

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

**Notes**: Same text as v2, now strictly valid: `section` is an optional
column, and an absent value `in` a list is false. `Everyone` and `Targets`
need Assigning to declare a classification. `ReleaseAlreadyExists` stays
handled (it means "already done"). **Warnings: none.** Its sibling
`PublishedAcceptingAssignmentGetsGradeItem` writes Itemizing.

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
  where not Roling.holdsRoleNamed (user: claimer, context: forum, name: courseStaffRole)
  then
    role = Roling.ensureRole (name: courseStaffRole, capabilities: staffCapabilities)
    Roling.grant (user: claimer, context: forum, role)
```

**Notes**: As in v2. **Warnings: none.** Its sibling
`ClaimedStudentSeatReceivesPublished` writes Assigning.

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
  where role in Roling.getRoles (user: holder, context: forum)
  then Roling.revoke (user: holder, context: forum, role)
```

**Notes**: As in v2. **Warnings: none** (no sibling).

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

**Notes**: Same text as v2, now strictly valid: an unassigned task's
`assignee` is absent, and `=` with an absent value is false.
**Warnings: none** (no sibling).

---

## Requests

No request here draws a section-9 warning (K6).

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

**Notes**: As in v2. The first line replaces the guard R12.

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

**Notes**: As in v2.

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

**Notes**: As in v2. A refusal of `start` now rolls back the post too (the
original kept it); that refusal cannot happen for a new post.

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

**Notes**: As in v2. `Posting.create` sets off reactions that write
Formatting, Linking, and Revising; the next step reads none of them, so no
step warning.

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
  check readable (post) otherwise NotFound
  answer (post: thePost (post))

view readable (post)
  where exists Posting.getPost (post) and intact (item: post)

view thePost (post) : (author, content, createdAt, editedAt, rendered)
  p = Posting.getPost (post)
  include p
  rendered = Formatting.getRendered (target: post)
```

**Notes**: As in v2. `include p` fills the four header fields the body does
not bind itself. A post with no rendered text leaves the case out, and a
`: (fields)` view with no row is a fault, like the original former's broken
promise.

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

**Notes**: As in v2; `.address` on an action call is now stated in the
draft. `register` sets off R3, which writes Roling; no later step reads
Roling. A refusal after `register` rolls back the account (auth.md says the
original kept it).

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
  Roling.requireCapability (user, context: forum, capability: "roster:manage")
  Rostering.dropSeat (seat)
  answer (seat)
```

**Notes**: As in v2.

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

**Notes**: As in v2.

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

**Notes**: As in v2. `existing` is still bound with its own code: v3 would
let `check Posting.getPost (post).author = user otherwise Forbidden` cover a
missing post too, but then a missing post would answer `Forbidden` instead
of `PostNotFound`.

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
  where Roling.hasCapability (user, context: forum, capability: "submissions:view-all")
```

**Notes**: As in v2. `answer (submission: Submitting.getLatest (assignment,
submitter))` is not allowed: an answer field is not a condition, so a lookup
there needs a binding with `otherwise none`.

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

**Notes**: As in v2.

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
  where Roling.hasCapability (user, context: forum, capability: "moderate")
     or not Roling.hasCapabilityHolder (context: forum, capability: "administer")
```

**Notes**: The two alternative `where` blocks of the original are one `where`
again: the line continues onto `or`. v1 and v2 needed two bindings.
`mayNotModerate` is gone: callers write
`check mayModerate (user) otherwise Forbidden`.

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

**Notes**: As in v2. `author` stays a binding, which leaves every row out
when the post is missing, as the original did. Written inline as
`where user != Posting.getPost (post).author`, a missing post would make the
condition false under the lookup rule but true under the absent-value rule
(`!=` with an absent value is true); see "What v3 showed", section 2.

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
    include s
    cells : many (item, grade, score, status)
      for each i in items
      item = i.item
      g = Grading.getGrade (learner, item) otherwise none
      include g
```

**Notes**: The original's response, field for field, in one view with one
grade lookup per cell: `include g` of an absent grade makes `grade`, `score`,
and `status` absent (`null` for the client). `include s` fills `rosterName`,
`email`, and `section`; `learner` is renamed by hand. The cells iterate the
view's own `items` instead of querying again. Nested fields see `learner`
and `items` from around them (K4). The nested headers name the fields once,
as the top-level header does, so v2's two styles (bind by name versus
`select`) are one.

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
  where intact (item: c.item)
  conversation = c.conversation
  root = c.root
  item = c.item
  createdAt = c.createdAt
  post = thePostSummaryOf (item)
  category = Categorizing.getHome (item) otherwise none
  tags = Tagging.getTags (target: item)
  locked = Locking.isLocked (target: conversation)
  resolved = Resolving.isResolved (question: item)
  include theThreadStatsOf (conversation)

view thePostSummaryOf (item) : optional (author, content, createdAt, editedAt)
  p = Posting.getPost (post: item)
  include p

view publicThreadPosts (conversation) : many (node, item, author, createdAt)
  for each t in Conversing.getThread (conversation)
  include t
  where intact (item)
  p = Posting.getPost (post: item)
  include p

view theThreadStatsOf (conversation) : (replyCount, lastActivityAt, participants)
  posts = publicThreadPosts (conversation)
  replyCount = count (for each p in posts where exists Conversing.parentOf (node: p.node))
  lastActivityAt = max (for each p in posts select p.createdAt)
  participants = distinct (for each p in posts select p.author)
```

**Notes**: Same text as v2. A thread with no public posts now has an absent
`lastActivityAt` (`max` of an empty list), so the field is `T | null`,
as the original's `first` gave no value. Rows keep the query's activity
order, which v3 now states.

**`include c` is still out.** v3's rule ("binds those header fields that the
body does not bind itself") would have `include c` fill `conversation`,
`root`, `item`, `createdAt`, and also `lastActivityAt`, from the query's
own column. That column is the wrong value: the field must be
`theThreadStatsOf`'s latest *public* activity. Whether a second `include`
can still fill a field the first one filled is not said (K2). If the earlier
`include` wins, writing `include theThreadStatsOf (...)` before `include c`
would work, but the meaning would then hang on line order in a declarative
body. So the four fields stay bound by hand.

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
    include p
  present : many (user)
    for each user in TaskListMembership.getHoldersOfRoleNamed (context: list,
                                                               name: taskListMemberRole)
  openTasks = count (for each t in TaskLists.getItems (category: list)
                     where Tasking.getTask (task: t, at).state = Open)
```

**Notes**: Same response shape, without v2's helper view: a lookup inside a
list's `where` makes it false when the task is missing. `members` fills both
fields with `include p`. `present` binds its one field with the `for each`
variable (K3), which gives the original's `[{ user }]` rows without v2's
`select (user: u)`. `list` is both an input and a field.

---

## What v3 showed

v3 closes what v2 left open in order and absence. R11 no longer depends on
its name, because sibling heads are read first. R8 is one flat reaction, and
the build would flag the order mistake I made in v1. R13 and R16 are strictly
valid. F1 is one view with one grade lookup per cell, F3 needs no helper view,
and V2 is one `where` again. Every view now produces its fields one way. The
new findings come from the warnings. Checked against all of Commons, they fire
on R3, R4, and R8: R8's four point at real duplicate work in Commons, but R3's
and R4's are false alarms whose only fix is merging unrelated reactions. And a
lookup inside a condition now has two rules that disagree on `!=`.

### 1. What v3 still cannot express, or expresses badly

1. **Write/write warnings fire where the order cannot matter** (R3 with
   `RepairInitialAdminRosterBootstrapOnLogin`; R4 with
   `ReplyNotifiesParentAuthor` and `ReplyMentionsNotify`). Three reactions on
   `Conversing.reply` each add notifications for a different audience; the
   only way to silence the warnings is one reaction with three `for each`
   blocks, which reads worse than three named reactions. R8's four warnings
   are different: they find real duplicate work (Commons clears Bookmarking,
   Pinning, Reacting, and Tagging on purge both directly and through R9),
   harmless only because clears are idempotent. Also, a reaction's warnings
   depend on reactions in other files, which a reader of its file cannot
   see. *Suggestion:* warn on write/write only when the writes do not commute
   (the build can tell from the SSF action effects: adding distinct records
   and clearing commute, setting a field does not), and report repeated
   identical calls as "duplicate work" instead. List every warning in the
   trigger's flow tree.
2. **A lookup inside a condition has two rules that disagree** (R4, V3, Q9).
   "Inside a condition ... the condition is false" (the lookup rule) versus
   "In a comparison it equals nothing: ... `!=` is true" (the absent-value
   rule). `where user != Posting.getPost (post).author` is false by the
   first and true by the second, and the two-line form with a binding and
   `otherwise none` is true. Texts that look equivalent mean different
   things. I kept such lookups bound, so no example depends on the answer.
   *Suggestion:* one rule: a lookup that finds nothing is an absent value, and
   the comparison rules decide; a `where`, `check`, or `if` whose value is
   absent is false.
3. **A head's facts can go stale before its body runs, without a warning.**
   Heads are read first, then bodies run in name order, so a sibling body may
   change what a head relied on. The warning covers "one's body reads what
   another's writes", not heads. In the examples this is harmless (R11's
   conversation still exists when its body runs), but a head that found a
   post and a sibling body that deletes it would leave a body acting on a
   deleted post, probably a refusal that fails the flow. *Suggestion:* warn
   when a head reads a concept that a sibling writes and the body calls an
   action of that concept.
4. **`include` can fill a field with the wrong meaning, and two `include`s
   may compete** (F2). `include c` would fill the feed's `lastActivityAt`
   from the query's column (all activity) instead of from `theThreadStatsOf`
   (public activity). Which of two `include`s wins is not said. The feed
   binds four fields by hand. *Suggestion:* let `include` name what it fills
   (`include c (conversation, root, item, createdAt)`), or make a field
   offered by two `include`s an error.
5. **Ending expired sessions** (R12): still outside the language, by design.
   Commons loses that write until a timer or Sessioning does it.
6. **Classification values on `String` fields** (R13, R14, R15, R16, F3): a
   concept change, not a language one, as before.

### 2. Rules in v3 that are still ambiguous

- "the build warns when two reactions on the same action write the same
  concept (themselves or through what they set off), or when one's body reads
  what another's writes" (section 9). Not said: whether "what they set off"
  includes `after` reactions (I read no: they run in another flow); whether
  an action call counts as a read of its own concept (I read no); whether
  siblings are app-wide (I read yes, K1); and whether a reaction is checked
  against itself (R8 clears Formatting, and its own delete sets off R9, which
  clears it again; I read no).
- "The build warns when a step reads a concept that an earlier step's
  reactions write" (section 9). Not said: whether "earlier" follows paths.
  In R8, the `else if node = Conversing.getNodeByItem (...)` branch reads
  Conversing, and the `if` branch just before it deletes the post, whose
  reaction R9 writes Conversing. The two branches never both run. I read
  that the build follows paths and does not warn; a check that only looks at
  textual order would. Also not said: whether a step's own writes count
  (R8 unlocks, then the next `if` reads Locking). By the letter, they do not.
- "inside a condition (`where`, `check`, `if`, a list's `where`): the
  condition is false" versus "In a comparison it equals nothing: `=`, `<`,
  `>`, and `in` are false, `!=` is true" (section 3). Which applies to a
  lookup inside a `!=` or under `not`, and whether "the condition" is the
  innermost comparison or the whole `where` (gap 2). I avoided the case.
- "`include <row or view call>` binds those header fields that the body does
  not bind itself, from that row" (section 7). Not said: whether a field
  filled by one `include` counts as bound for a later one (F2, K2); and
  whether "the body binds itself" depends on line order (I read the whole
  body, regardless of order).
- "It must bind every field the header names (an input of the same name
  counts)" (section 7). Not said whether a `for each` variable counts; I read
  yes, as the draft's own `gradebook` binds `student` that way (K3, F3's
  `present`).
- "The variable of a `for each` inside a list or a nested field is local to
  it." (section 2). Only the `for each` variable is mentioned. I read
  everything bound in a nested field's body as local to it, and the body as
  seeing the names around it (K4, F1's `learner`, `item`, `g`).
- "A line continues ... onto a next line that starts with `and` or `or`"
  (section 2). I read it to cover `or` between triggers in a `when` (K5, R7),
  not only `or` in conditions.
- "as an argument: not allowed; bind it first" (section 3). Not said
  whether an answer field (`answer (submission: Submitting.getLatest (...))`)
  or a `select` counts as an argument. I read yes: a lookup there must be
  bound with `otherwise none` (Q10).
- "`after` reactions run once the flow commits, each in its own flow, in
  name order" (section 9). Not said whether a later `after` flow sees an
  earlier one's commits (I read yes), or whether `after` reactions set off by
  an `after` flow's own actions run in turn (I read yes, as for any flow).

### 3. Where v3 reads worse than v2

- **Warnings.** The same text now draws seven warnings (R3 one, R4 two,
  R8 four). R8's four are new in v3 (they come through R9's cascade); R3's
  and R4's would also have fired under v2's rule (siblings calling the same
  concept). I missed them in the v2 report because I did not check siblings
  outside the 32 examples. Five of the seven ask for merges that would make
  the text worse, or for a change to Commons.
- **Reading a condition takes more care.** Whether `x != <something>` holds
  when nothing is found depends on whether the something is a lookup written
  inline or a name bound with `otherwise none` (gap 2). In v2, a lookup inside
  a condition was not allowed, so the question did not arise.
- **Two moments in one reaction.** A reaction's head reads the state right
  after the trigger, while its body runs later, after the sibling bodies that
  sort before it. That is what fixes R11, but a reader now has to hold both
  moments in mind (gap 3). v2's model, one reaction after another, was
  simpler, though wrong for R11.
- Everything else reads the same or better: R7's wrapped trigger, V2's
  single `where`, R8 and R9 without nesting, F1 and F3 without helpers or
  `select`.

### 4. Line counts

Counted as lines inside code blocks, continuation lines included: Before is
the quoted TypeScript (helpers included); After leaves out blank lines and
`--` comments.

| Group | Before | v1 | v2 | v3 |
| --- | ---: | ---: | ---: | ---: |
| Reactions R1–R16 | 240 | 127 | 122 | 119 |
| Requests Q1–Q10 | 233 | 65 | 67 | 67 |
| Views V1–V3 | 29 | 12 | 11 | 10 |
| Formers F1–F3 | 130 | 57 | 57 | 52 |
| Shared declarations | — | 12 | 16 | 16 |
| **Total** | **632** | **273** | **273** | **264** |

As in v2, R3 and R7 also cover their twin reactions (about 25 more lines of
TypeScript that the Before column does not count). The savings over v2 come
from R8 (no nesting, no `leafNodeOf`), F1 (`include` for the cells and
learners), F3 (no helper view), and V2 (one `where`).
