# Commons compositions in language v2

The 32 Commons examples from `commons-before-after.md`, rewritten in the
composition language draft v2 (`language-v2.md`). Each example has: what it
does, **Before** (copied unchanged from `commons-before-after.md`), **After**
(language v2), and **Notes** (meaning changes, readings of the draft, gaps).
"v1" means the rewrite in `language-v1-examples.md`.

## Conventions and readings

Conventions, as in v1:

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
  path with `at`; without it, v2 would use the request's name as the path,
  which differs from every Commons path.

v2 settles most of v1's readings (section 12). The ones I still had to choose
are below; the Notes refer to them as (J1), (J2), and so on.

- **(J1) A lookup is always bound before it is used.** Section 3: "Where a
  lookup may find nothing, the text always says what happens." I read that a
  lookup may stand only where its line says what "nothing" means: a head or
  view binding (the case is left out), `if name =`, `otherwise`, `exists`, or
  `no`. So I never put an optional query inside a condition, an argument, or a
  comprehension; I bind it first, or move it into a small view. The draft's
  own `check Posting.post (post).author = user otherwise Forbidden` suggests
  `otherwise` on a `check` might cover a lookup inside it; I did not rely on
  that.
- **(J2) An input with the same name as a header field fills that field**
  (F3's `list`).
- **(J3) Without `order by`, a view keeps its `for each` list's order**
  (F2: the query already sorts by activity).
- **(J4) `include` binds every field of the row, including those the header
  leaves out**, as the draft's comment says ("author, title, and p's other
  fields"). Since names cannot be bound twice, two includes that share a
  field, or an include and a binding, clash (F2).
- **(J5) Continuation lines are indented freely** while a bracket is open; I
  align them with the bracket.
- **(J6) The variable of a comprehension or nested block is local to it**, so
  reusing `p` in sibling comprehensions is not shadowing.
- **(J7) `.field` applies to an action call** with several outputs
  (`Inviting.verify (...).address`): "The same holds for an action's
  outputs."
- **(J8) An `after` reaction's head reads the state after the commit**, its
  `when`-style bindings hold the trigger's values, and `now` in it would be its
  own flow's instant.

## Shared declarations

Constants, computations, and views used by several examples. `activeUser` is
V1; `leafNodeOf` and `rootConversationOf` are with R8.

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
(`Flag`, `set of`). `intact` is `forum/threads.ts`, lines 18–20. The capability
lists now wrap inside their brackets.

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

**Notes**: As in v1. The named siblings become two steps in order; neither
action refuses, and neither reads the other's concept.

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

**Notes**: Line for line. A node with no conversation leaves the reaction out,
as the original's `where` did. `ItemAlreadyRegistered` cannot happen (only
placement registers, and a reply refuses an item already placed); unhandled,
it would fail the flow, and `/threads/reply`'s flow tree lists it, as
Commons' wire type already does. v2 no longer warns about it.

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

**Notes**: One reaction now replaces two Commons reactions,
`BootstrapAdminOnRegister` and `BootstrapAdminOnLogin` (`access/auth.ts`,
lines 30–44, the same body on `Authenticating.authenticate`), so I renamed it.
Both triggers bind `user` from their output. `grant`'s two refusals cannot
happen (role just ensured; nobody holds `administer`) and are left
unhandled, now without warnings.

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

**Notes**: As in v1, except `parentItem` is bound on its own line instead of
being nested in `getPost`'s argument (J1), and the long `notify` call wraps.
Reads that do not depend on the subscriber come before the `for each`. One
edge changes, as in v1: a subscriber with no account was not notified in the
original (the negated view failed); here `isMentionedIn` fails, so `not`
holds and they are. Subscribers always have accounts.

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

**Notes**: As in v1. `isNotYetNotifiedAbout` only wrapped a one-column query,
so it is inlined. `otherUsersMentionedIn` (V3) is a one-field many view, so
its rows are users. The input `post` is the same value as the original's
output `post`.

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

**Notes**: `after` gives what notifications.md asks: "a missing account email,
rendering fault, queue refusal, or later SMTP failure cannot retract" the
inbox entry. The reaction runs in its own flow once the notification is
committed, so neither a fault in `notificationMailText` nor
`MailRecipientInvalid` can undo it; v1's `on MailRecipientInvalid: ignore`
is gone. Changes in meaning: the mail is queued in a separate transaction,
after the request has committed (and, since answers are sent after commit,
possibly after the client has its answer); and Commons' wire type listed
`MAIL_RECIPIENT_INVALID` among `/threads/reply`'s errors, which it no longer
can be. **Not said**: what happens when an `after` flow fails (dropped,
logged, retried?), and whether `at` here should be the trigger's instant (as
written) or the new flow's `now` (J8).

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
  when TaskLists.ensureCategory (name: key) : (category: list) or TaskLists.renameCategory (name: key) : (category: list)
  roster = taskListMembers (key)
  role = TaskListMembership.getRoleByName (name: taskListMemberRole)
  for each profile in Profiling.getProfilesOf (users: roster)
  then TaskListMembership.ensureGrant (user: profile.user, context: list, role)
```

**Notes**: One reaction replaces `OpenedTaskListAdmitsItsMembers` and
`ExtendedTaskListAdmitsItsMembers` (`tasks/lists.ts`, lines 86–94, the same
body on `TaskLists.renameCategory`). **Expresses badly**: with both triggers
the `when` line is 121 characters, and it cannot wrap: `or` sits outside any
bracket, and v2 continues a line only inside one. The role is read once, before the `for each`; the original read it
per profile, with the same result. `RoleNotFound` cannot happen and is left
unhandled.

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
    if conversation = rootConversationOf (item)
      if Locking.isLocked (target: conversation)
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
    else if node = leafNodeOf (item)
      Conversing.remove (node)

view rootConversationOf (item) : optional (conversation)
  node = Conversing.getNodeByItem (item)
  where no Conversing.parentOf (node)
  conversation = Conversing.getConversation (node)

view leafNodeOf (item) : optional (node)
  node = Conversing.getNodeByItem (item)
  where not Conversing.hasChildren (node)
```

**Notes**: One reaction again, as in the original. `if ... else if node =`
says purge.md's rule directly: "If Posting is already absent, it asks
Conversing to remove a leaf node; otherwise successful Posting deletion
delegates that request to ordinary post cleanup." The two views keep each
branch to one line: `if name =` takes no extra condition, so without
`leafNodeOf` the leaf-node branch would be an `if` inside an `if`, as the
conversation unlock still is.

**Order now matters inside the body, and I changed it.**
`Posting.delete` sets off R9 at once, which removes the root's node when it
has no replies; after that, `rootConversationOf` finds nothing. So the
conversation unlock must come before the delete, and I put the delete last.
The original listed `post` first; I could not confirm whether its sibling
branches all read the state before any of them ran. My v1 rewrite got this
wrong: its separate `PurgeUnlocksRootConversation` ran after the main
reaction's delete, so a reply-less root's conversation stayed locked.

The `if` guards make `PostNotFound` and `TargetNotLocked` impossible; they
are left unhandled.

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
    if node = leafNodeOf (item: post)
      Conversing.remove (node)
```

**Notes**: One reaction, step for step with the original, using R8's
`leafNodeOf`. The eight clears refuse nothing. The input `post` is the same
value as the original's output.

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

**Notes**: As in v1: an `if` and a `for each` block, and `.is.not` becomes
`where question != item`. `ResolutionNotFound` cannot happen in either block.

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

**Notes**: The three-read chain is R8's `rootConversationOf`. **Correct only
because of its name.** Reactions to `Trashing.purge` run in name order, and
R8 deletes the post, which (through R9) removes a reply-less root's node. This
reaction must read the node first. It does, because
`PurgeClearsConversationSubscriptions` sorts before
`PurgeClearsCoreForumState` ("Con" < "Cor"). Renamed, say, to
`PurgeUnsubscribesConversation`, it would run after R8 and silently stop
clearing subscriptions of reply-less threads. v2 warns only when two siblings
call actions of the same concept (Subscribing vs. Conversing here: no
warning).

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

**Notes**: v2 drops this guard on purpose: "ending stale sessions is
Sessioning's job or a timer's". The answers stay the same:
`Sessioning._getUser` without `at` already reads an expired session as
absent. What is lost until Sessioning or a timer does it is the write:
expired sessions are no longer ended. Small change: if `Sessioning.end`
refused, the original never answered; now the request answers
`Unauthorized`.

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

**Notes**: As in v1. `Everyone` and `Targets` are values (Assigning's audience
is a fixed set), so Assigning would declare a classification. `section` is
`String | Null`: an absent section in `x in <list>` is not covered by the
rules for absent values (section 3 allows only answering, passing to an
optional part, and `exists`/`no`), so strictly this is a type error. I read
it as false. `AssignmentNotFound` and `AssignmentNotPublished` cannot happen
right after a publish. `ReleaseAlreadyExists` stays handled: it means
"already done", and the original stopped silently on it.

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

**Notes**: As in v1. The literal in the original's trigger is a `where` line,
as v2 now says. `Staff` is a value: seats are `STUDENT` or `STAFF`.
`grant`'s two refusals cannot happen.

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

**Notes**: As in v1. The original's implicit join is the membership test
`role in <many query>`. `GrantNotFound` cannot happen.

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

**Notes**: As in v1. `assignee` is `String | Null`; comparing an absent value
with `=` is, strictly, a type error under section 3, which allows only
answering it, passing it to an optional part, and `exists`/`no`. I read the
comparison as false, as the original did. The strict form needs an `exists`
test first: `where exists t.assignee and t.assignee = user`, if `exists` may
take a field. `TaskNotFound` and `TaskCanceled` cannot happen.

---

## Requests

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

**Notes**: As in v1. The first line replaces the guard R12. Header inputs are
required, which is the original's input contract.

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

**Notes**: As in v1. Three disjoint branches became one path with two exits,
in the original's precedence. `ItemAlreadyTrashed` answers its own code.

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

**Notes**: Taking the row apart makes this read like the original. Meaning
change, as in v1: threads.md says a refusal after Posting creation "can leave
an unplaced post"; here the post rolls back too. v2 could keep it with
`on ItemAlreadyInConversation: answer error ItemAlreadyInConversation` under
`start`, but that refusal cannot happen for a new post.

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

**Notes**: As in v1. Its flow tree lists `ItemAlreadyRegistered` (R2) among
its errors, and no longer `MailRecipientInvalid` (R6 is now `after`).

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

**Notes**: The header names the five fields once, and `include p` fills four
of them; v1's 100-character `select` is gone. `: (fields)` is "exactly one
row": a post with no rendered text leaves the case out, and a `: (fields)`
view with no row is a fault, which matches the original former's promise.
`notReadable` is gone; the `otherwise` on the check replaces it.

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

**Notes**: The header wraps inside its parentheses. `.address` on the call is
(J7). Every failure is a refusal that answers its own code. Meaning change, as
in v1: auth.md says a failure after `register` leaves the new account in
place; here it rolls back. v2 could keep it with
`on ProfileAlreadyExists: answer error ProfileAlreadyExists` under
`createProfile` and the same for each refusal of `claim`; I kept the rollback,
which seems to be the better behavior. `"email"` stays a string: Inviting does
not interpret channels.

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

**Notes**: As in v1. `requireCapability`'s `Forbidden` answers the request.
`dropSeat` returns the seat it was given, so the answer uses the input.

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

**Notes**: As in v1, with the header wrapped. The administrator role comes
from R3, reacting to `register`.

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

**Notes**: As in v1. The original branches were disjoint, so this order gives
the same answers. For a post with no conversation node, the original timed
out; v2 requires an answer, and I chose `NotFound`. R9 does the cleanup.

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

**Notes**: As in v1, and now exact: an absent value is answered as `null`,
typed `T | null` for the client, as the original did. The request cannot be
named `latest`, because names share one namespace and `latest` is the
variable.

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

**Notes**: The draft's `signedInUser` with Commons' names. `getUser` without
`at` uses Sessioning's own clock, as before.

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
  moderator = Roling.hasCapability (user, context: forum, capability: "moderate")
  administered = Roling.hasCapabilityHolder (context: forum, capability: "administer")
  where moderator or not administered
```

**Notes**: As in v1. The two alternative `where` blocks become one `or`. As
one `where`, the condition is 150 characters, and v2 continues a line only
inside a bracket, so it could wrap only by putting the whole condition in
parentheses, which is a trick. Binding the two flags reads better.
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

**Notes**: The header names the one field; the body binds it. A handle with no
account leaves its row out, and a missing post leaves out every row, both as
before.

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
  learners =
    for each s in Rostering.getActiveStudents ()
    order by s.rosterName
    cells =
      for each i in Itemizing.getItems ()
      grade = Grading.getGrade (learner: s.user, item: i.item).grade otherwise none
      score = Grading.getGrade (learner: s.user, item: i.item).score otherwise none
      status = Grading.getGrade (learner: s.user, item: i.item).status otherwise none
      select (item: i.item, grade, score, status)
    select (learner: s.user, rosterName: s.rosterName, email: s.email,
            section: s.section, cells)
```

**Notes**: One view, with nested blocks, giving the original's response
field for field: `items` is the query (its columns are the former's fields),
learners are sorted, and each cell is `{ item, grade, score, status }` with
absent values as `null`. **Expresses badly**: the grade is looked up three
times, once per field. v1 bound it once (`g = ... otherwise none`) and read
`g.grade`; in v2 an absent value may not have `.field` taken, and `include`
of an absent row is not defined. With `g = ... otherwise none` and
`select (item: i.item, grade: g)` it is one line, but the cell becomes
`{ item, grade: { grade, score, outOf, status, feedback } | null }`, a
different response that also exposes `outOf` and `feedback`. Also, the outer
view binds its fields by name while each nested block ends in `select`: two
ways to produce fields in one view.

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

**Notes**: Every piece of the original has a form, and the two helper views
shrink with `include`. Meaning is as before: a conversation whose root post is
gone is left out (`post` binding), which feed.md says; the rows keep the
query's activity order (J3).

**`include c` would clash.** The feed query's row has a `lastActivityAt`
column, and so does `theThreadStatsOf`; with `include c` both would bind it
(J4). So the four fields from `c` are bound one by one, and the header lists
twelve names that the body then binds again. The original former had the
same problem and solved it by listing the fields it kept.

`arranged descending, first` becomes `max`. On a thread with no public posts
the original's `first` gave no value; what `max` of an empty list gives is not
said, and `theThreadStatsOf` is "exactly one row", so the field is either
absent (`T | null`) or a fault.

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
  members =
    for each p in Profiling.getProfilesOf (users: taskListMembers (key: detail.name))
    select (user: p.user, displayName: p.displayName)
  present =
    for each u in TaskListMembership.getHoldersOfRoleNamed (context: list,
                                                            name: taskListMemberRole)
    select (user: u)
  openTasks = count (for each t in TaskLists.getItems (category: list)
                     where isOpenTask (task: t, at))

view isOpenTask (task, at)
  t = Tasking.getTask (task, at)
  where t.state = Open
```

**Notes**: Same response shape. Nested blocks replace v1's bound lists. `list`
is both an input and a field (J2). `present` still needs `select (user: u)`,
because a one-column list is a list of users and the original answered
`[{ user }]` rows. The open-task test moved into the view `isOpenTask`: a
missing task must say what happens (J1), and a comprehension's `where` has no
place for a binding, while a view's binding leaves the case out. A missing
category gives no row, as the original's `.optional()` did.

---

## What v2 showed

Most of v1's gaps are closed. R8 and R9 are one reaction each again, and R8
now states purge.md's rule as an `if ... else if node =`. R3 and R7 each
absorb their twin reaction (`when A or B`). R6 runs `after` the commit, as
notifications.md asks. Q3 takes a row apart, Q5 and F2's helpers fill their
fields with `include`, Q10 answers `null`, and F1 is one view with the
original's exact response. Long calls and headers wrap inside brackets. The
build no longer warns about refusals that cannot happen. What remains is
mostly about order and absence. Reactions to one action run in name order,
and one example's correctness now depends on a name. An absent value
still cannot have a field taken or be compared. `include` binds more names
than the header asks for.

### 1. What v2 still cannot express, or expresses badly

1. **Order between sibling reactions depends on their names, and nothing
   checks it** (R11 with R8). R8 deletes the post, and R9 (set off at once)
   removes a reply-less root's node; R11 must read that node first. It does
   only because `PurgeClearsConversationSubscriptions` sorts before
   `PurgeClearsCoreForumState`. Renamed `PurgeUnsubscribesConversation`, it
   would silently stop clearing subscriptions. v2 warns only when two
   siblings call actions of the same concept; here one reads (Conversing)
   what the other's cascade writes. *Suggestion:* extend the warning to "a
   sibling reads a concept that another sibling, or what it sets off,
   writes", with the same advice: put them in one reaction (R11's step fits
   in R8's body as `if conversation = rootConversationOf (item)`).
2. **Order of steps inside one body has the same hazard, also unchecked**
   (R8). `Posting.delete` sets off R9 before the next step, so the root
   conversation must be unlocked *before* the delete; I moved the delete to
   the end. My v1 rewrite had this wrong. *Suggestion:* the same check within
   a body: warn when a step reads a concept that an earlier step's reactions
   write.
3. **Fields of an optional row** (F1). `.field` of an absent value is a type
   error and `include` of an absent row is not defined, so the gradebook cell
   looks up the same grade three times
   (`Grading.getGrade (...).grade otherwise none`, then `.score`, then
   `.status`). *Suggestion:* `include g` of an absent row makes each of its
   fields absent.
4. **`include` binds fields the header does not ask for, so two rows that
   share a column cannot both be included** (F2: the feed query's
   `lastActivityAt` and `theThreadStatsOf`'s). The feed binds four fields by
   hand instead. *Suggestion:* `include` binds only the header's fields not
   bound otherwise; the rest stay reachable through the row's name.
5. **Nullable columns** (R13 `student.section`, R16 `t.assignee`). A
   `String | Null` column read through a row is, by section 3, an absent value
   usable only by answering, passing, or `exists`/`no`; so `t.assignee = user`
   and `student.section in targets` are type errors. I wrote them anyway and
   read them as false. *Suggestion:* say that `=` and `in` with an absent
   value are false and `!=` is true; or that `exists t.assignee` narrows it.
6. **A lookup inside a comprehension's condition** (F3: "is this task
   open"). A comprehension has `where` but no binding, so the lookup moved
   into a helper view, `isOpenTask`. *Suggestion:* say that a lookup that
   finds nothing makes a `where` false, or allow a nested block (which has
   bindings) wherever a list is expected, not only as a field.
7. **`if name =` with a further condition** (R8, R9). The root-conversation
   unlock is an `if` inside an `if`; the leaf-node branch needed the view
   `leafNodeOf` to stay one line. *Suggestion:* `if node = <lookup> where
   <condition>`.
8. **Long lines that are not inside brackets** (R7's two triggers, 121
   characters; V2's `or` condition, 150 characters). `or` between triggers or
   conditions cannot wrap. *Suggestion:* a line also continues when the next
   line starts with `or` or `and`.
9. **What happens when an `after` reaction fails** (R6). The draft says its
   failure cannot undo the trigger, but not whether it is dropped, logged, or
   retried, nor where it shows (the request has already answered).
   *Suggestion:* say it is logged with a trace id and not retried, and list
   `after` reactions in the flow tree, apart from those that can affect the
   answer.
10. **`max` of an empty list** (F2's `lastActivityAt` for a thread with no
    public posts), in a view that promises exactly one row. *Suggestion:*
    `max`, `min`, and `first` of an empty list are absent.
11. **Ending expired sessions** (R12). v2 moves it out of the language, which
    is fine, but Commons has no timer yet, so this rewrite loses the write
    until the outside-world piece exists.
12. **Keeping earlier writes after a later refusal** (Q3, Q6) is now
    expressible (`on Code: answer error Code`), but one line per refusal; I
    kept the rollback.
13. **Classification values on `String` fields** (R13, R14, R15, R16, F3), as
    in v1: a concept change (Assigning, Rostering, Tasking), not a language
    one.

### 2. Rules in v2 that are still ambiguous

- "Where a lookup may find nothing, the text always says what happens
  (sections 4–7)." (section 3). It does not list the places a lookup may
  stand. I read it as: only where its own line says what "nothing" means (a
  head or view binding, `if name =`, `otherwise`, `exists`, `no`), never
  inside a condition, an argument, or a comprehension (J1). The draft's own
  `check Posting.post (post).author = user otherwise Forbidden` puts a lookup
  inside a `check`; it is unclear whether `otherwise Forbidden` then also
  covers "no post".
- "`otherwise none` keeps an **absent** value: it may be answered ...,
  passed to an optional part, or tested with `exists x` / `no x`; using it
  anywhere else is a type error." (section 3). Unclear whether a nullable
  column (`String | Null`) is an absent value (I read yes, which makes R13
  and R16 type errors; see gap 5), and whether `exists` takes a field
  (`exists t.assignee`).
- "`include <row or view call>` binds all of that row's fields at once."
  (section 7). It does not say whether fields the header leaves out are bound
  too (the draft's comment says yes: "author, title, and p's other fields"),
  so whether they can clash (J4, F2). It also does not say what `include`
  does with an absent row (F1), or whether a query call can be included
  directly (`include Posting.getPost (post)`); I bound the row first, as the
  draft does.
- "It binds the header's fields by name" (section 7). I read an input with
  the same name as filling that field (J2, F3's `list`). Not said: must every
  header field be bound (I assumed yes), and why the top level binds fields
  while a nested block ends in `select`.
- "A nested list is a field whose value is an indented block: the same body
  syntax, ending in `select`." (section 7). Only a field? F3 wanted a block
  for a list that is not answered (open tasks to count).
- "Reactions on the same action run in the order of their names" (section 9).
  Not said: where a `when A or B` reaction falls (I assume its own name, for
  each trigger), and how `after` reactions are ordered.
- "Several triggers that bind the same names may share one body" (section 4).
  I read that the names must also have the same types, and may come from
  inputs in one trigger and outputs in another (R3 and R7 bind from the same
  sides, so they do not test this).
- "A line continues while a parenthesis or bracket is open." (section 2).
  The continuation line's indentation is not said; I aligned it with the
  bracket and read it as free (J5).
- "A reaction written with `after` instead of `when` runs in its own flow
  once the triggering flow has committed" (section 4). Not said: what its
  head reads (I read the state after the commit, J8); whether `now` in it is
  a new instant (I read yes, so R6 passes the trigger's `at` instead); what
  happens on failure (gap 9); and whether an `after` reaction runs once per
  call when the flow made the same call twice.
- "share one namespace (no shadowing)" (section 2). Not said whether the
  variable of a comprehension or nested block is local (J6: I reuse `p`),
  whether fields bound by `include` enter the namespace and can clash with a
  view or constant name, and whether a variable named `at` conflicts with
  `at "/path"` in a request header (F3's view uses `at`).
- "The same holds for an action's outputs." (section 3). I read it as
  allowing `.field` on an action call (`Inviting.verify (...).address`, Q6)
  (J7).
- Order without `order by` (section 7) is not stated; I read that a view keeps
  its `for each` list's order (J3), which F2 relies on. The draft's own
  `homeFeed` adds `order by` over a query already sorted by activity, which
  suggests it may be needed.

### 3. Where v2 reads worse than v1

- **Sibling order** (R11): v1 ran siblings in declaration order, which a
  reader sees in the file; v2 runs them in name order, which nobody reads as
  meaningful, and R11 depends on it.
- **F2's feed**: the header lists twelve fields and the body binds four of
  them again by hand (`conversation = c.conversation`, ...), because
  `include c` would clash. v1's `select` named each field once.
- **F1's cells**: three identical lookups for one grade; v1 bound it once and
  took `.grade`, `.score`, `.status` (my v1 reading, now ruled out).
- **F3**: the open-task test needs the helper view `isOpenTask`; v1 wrote it
  inline in the comprehension (again my v1 reading).
- **Two ways to produce fields**: top-level views bind them by name, nested
  blocks end in `select`. v1 used `select` everywhere.
- **R13 and R16**: the natural text (`t.assignee = user`,
  `student.section in targets`) is now, strictly, a type error; v1's
  reading allowed it.
- **R7**: merging the twin makes a 121-character `when` line that cannot
  wrap.

### 4. Line counts

Counted as lines inside code blocks, continuation lines included: Before is
the quoted TypeScript (helpers included); After leaves out blank lines and
`--` comments.

| Group | Before | v1 After | v2 After |
| --- | ---: | ---: | ---: |
| Reactions R1–R16 | 240 | 127 | 122 |
| Requests Q1–Q10 | 233 | 65 | 67 |
| Views V1–V3 | 29 | 12 | 11 |
| Formers F1–F3 | 130 | 57 | 57 |
| Shared declarations | — | 12 | 16 |
| **Total** | **632** | **273** | **273** |

Same total as v1. In v2, R3 and R7 also replace `BootstrapAdminOnLogin` and
`ExtendedTaskListAdmitsItsMembers`, about 25 more lines of TypeScript that the
Before column does not count. Wrapping inside brackets adds lines (shared
constants, Q6, Q8, F2, F3), and taking out v1's split reactions and `select`
lists removes them.
