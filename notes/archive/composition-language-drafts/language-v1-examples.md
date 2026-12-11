# Commons compositions in language v1

The 32 Commons examples from `commons-before-after.md`, rewritten in the
composition language draft v1 (`language-v1.md`). Each example has: what it
does, **Before** (copied unchanged from `commons-before-after.md`), **After**
(language v1), and **Notes** (meaning changes, readings of the draft, gaps).
The "After" syntax of `commons-before-after.md` is called "the earlier
candidate" below.

## Conventions and readings

Conventions the task set:

- Queries drop the `_` prefix and keep their Commons names
  (`_getPost` becomes `Posting.getPost`).
- Error codes are UpperCamel (`NOT_FOUND` becomes `NotFound`).
- String literals become UpperCamel values only where the concept has a fixed
  set: Assigning's audience (`Everyone`, `Targets`), Rostering's seat kind
  (`Staff`), and Tasking's state (`Open`). These concepts declare the field as
  `String` today, so each would declare a classification instead. Notification
  kinds (`"followed_reply"`), the invitation channel (`"email"`), capabilities
  (`"moderate"`), and role names stay strings: Notifying, Inviting, and Roling
  store whatever string the application passes and have no fixed set.
- Requests take the Commons endpoint name in lowerCamel and keep the Commons
  path with `at`, since the draft does not say how a path is derived from a
  name.

Readings of the draft I chose; the Notes refer to them as (I1), (I2), and so on.

- **(I1) A one-column result is its value.** A query, view, or computation
  with one output column gives that value: `Locking.isLocked (target: x)` is a
  Flag, and `for each s in Subscribing.getSubscribers (target: c)` gives users.
  Several columns give a row, and `.field` selects. The draft says this for
  action outputs (section 6) and its examples rely on it for queries, but
  section 7 does not say it.
- **(I2) Several `where` lines mean `and`.** Head and view lines may come in
  any order; each sees the names above it, and a `for each` makes the lines
  below it run once per row.
- **(I3) A binding fails on any lookup with no row**, including a view with
  no row and `.field` of a lookup (`Posting.getPost (post: item).author`).
- **(I4) Parentheses group conditions:** `a or (b and c)`.
- **(I5) Answer fields are written like `select` fields:**
  `answer (post, node: started.node)`.
- **(I6) `.field` of an absent value is absent**, and comparing an absent
  value with `=` or `in` is false. Needed for `otherwise none` rows (F1) and
  for nullable columns such as `assignee: String | Null` (R16).
- **(I7) Refusals that cannot happen are left unhandled.** I write `on Code:`
  only for a refusal that can happen at that point. Each unhandled refusal in a
  reaction draws the build's warning (section 6); the Notes say which.
- **(I8) A `: one` view that yields no case is a fault**, like the original
  former's broken promise.
- **(I9) A comprehension's `select` may give a row**, written as in a view's
  one-line `select`: `(for each p in profiles select (user: p.user))`.
- **(I10) A `: many` view is a list,** like a many-row query, in `for each`,
  in a binding, and as a `select` field.
- **(I11) `when` binds; it does not match.** `(part: name)` in a `when` binds
  `name`, for inputs and outputs alike. A literal match
  (`.responds({ kind: "STAFF" })`) becomes a `where` line.
- **(I12) `order by` without a direction is ascending.**
- **(I13) No line wrapping.** The draft does not say how to continue a line,
  so long lines stay long, or I bound a name to shorten them.

## Shared declarations

Constants, computations, and one view used by several examples. `activeUser`
is V1.

```text
constant forum = "forum"
constant adminRole = "administrator"
constant initialAdminCapabilities = ["administer", "moderate", "pin", "roster:manage", "late-days:manage", "calendar:view-staff", "student-notes:manage"]
constant courseStaffRole = "course-staff"
constant staffCapabilities = ["roster:manage", "assignments:manage", "submissions:view-all", "grades:manage", "grades:view-all", "late-days:manage", "student-notes:manage", "calendar:view-staff"]
constant taskListMemberRole = "task-list-member"

computation notificationMailText (notification: Notifying.Notification) : (text: String)
computation notificationMailHtml (notification: Notifying.Notification) : (html: String)
computation setupSecretMatches (secret: String) : (matches: Flag)
computation taskListMembers (key: String) : (members: set of Authenticating.User)

view intact (item)
  where not Trashing.isTrashed (item)
```

The constants come from `access/capabilities.ts` and `tasks/capabilities.ts`;
the computation signatures from the generated read-back (`String`, `Bool`,
`Strings`), in SSF's words (`Flag`, `set of`). `intact` is
`forum/threads.ts`, lines 18–20. The two capability lists are 150-character
lines (I13).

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

**Notes**: The two named siblings become two steps in order; no change in
meaning, since neither action refuses and neither reads the other's concept.
The head is just `when`, so `then` costs a line and an indent level here.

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

**Notes**: Line for line. The head binding drops the case when the node has no
conversation (I3), as the original's `where` did, without the earlier
candidate's `otherwise skip`. `ItemAlreadyRegistered` cannot happen (a reply
refuses an item that is already placed, and only placement registers), so it
is left unhandled (I7) and the build warns. The default (fail the flow, answer
the code) matches Commons' generated wire type, which already lists
`ITEM_ALREADY_REGISTERED` among `/threads/reply`'s errors.

### R3. BootstrapAdminOnRegister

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
  where Authenticating.getUserCount () = 1
  where not Roling.hasCapabilityHolder (context: forum, capability: "administer")
  then
    role = Roling.ensureRole (name: adminRole, capabilities: initialAdminCapabilities)
    Roling.grant (user, context: forum, role)
```

**Notes**: Each `.is({ field: literal })` test on a one-column query is now
one condition (I1); the earlier candidate needed two lines each. `()` after
`register` writes no inputs, since none is used ("only the parts used are
written"). `Roling.grant`'s `RoleNotFound` (the role was just ensured) and
`GrantAlreadyExists` (the account is new) cannot happen: left unhandled, two
build warnings (I7). `BootstrapAdminOnLogin` is the same reaction on
`Authenticating.authenticate` and must still be written out again: v1 has no
`when A or B`.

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
  parentAuthor = Posting.getPost (post: Conversing.getItem (node: parent)).author
  for each subscriber in Subscribing.getSubscribers (target: conversation)
  where subscriber != replyAuthor and subscriber != parentAuthor
  where not isMentionedIn (user: subscriber, post: item)
  then Notifying.notify (recipient: subscriber, kind: "followed_reply", subject: item, link: item, at)

view isMentionedIn (user, post)
  username = Authenticating.getById (user).username
  where Posting.isMentioned (post, handle: username)
```

**Notes**: The reads that do not depend on the subscriber come before the
`for each`, so they run once; the original listed all six conditions in one
`where`. The draft's own `ReplyNotifiesWatchers` is nearly this text. The
negated view `isNotMentionedIn` became a positive view used with `not`. One
edge changes: for a subscriber with no account, the original's
`isNotMentionedIn` failed (no `username`), so they were not notified; here
`isMentionedIn` fails, so `not` holds and they are. Subscribers always have
accounts. `parentAuthor` nests one lookup in another's argument; if
`getItem` has no row the binding fails (I3), as the original's `where` did.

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

**Notes**: `isNotYetNotifiedAbout` only wrapped a one-column query, so it is
inlined as `not Notifying.hasFor (...)`. `for each` over a many view (V3) is
(I10). The original took `post` from the edit's output; I took the input, the
same value.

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
  when Notifying.notify (recipient, at) : (notification)
  email = Authenticating.getById (user: recipient).email
  text = notificationMailText (notification)
  html = notificationMailHtml (notification)
  then
    Mailing.enqueue (key: notification, recipient: email, subject: "New Commons notification", text, html, at)
      on MailRecipientInvalid: ignore
```

**Notes**: Computations are pure, so they sit in the head as bindings. The
unused `kind` and `message` are dropped. A missing account drops the case
(I3), as before. `on MailRecipientInvalid: ignore` follows notifications.md
("a missing account email, rendering fault, queue refusal, or later SMTP
failure cannot retract" the inbox entry); v1's default would fail the flow
and undo the notification. (Commons' wire type lists `MAIL_RECIPIENT_INVALID`
as a `/threads/reply` error, which contradicts the prose; I followed the
prose.) **Cannot express**: a fault in `notificationMailText` rolls back the
whole flow, notification included (decided: faults are never handled), but
the prose says a rendering fault must not retract it. v1 has no best-effort
or after-commit reaction. The `enqueue` line is 110 characters (I13).

### R7. OpenedTaskListAdmitsItsMembers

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
  roster = taskListMembers (key)
  role = TaskListMembership.getRoleByName (name: taskListMemberRole)
  for each profile in Profiling.getProfilesOf (users: roster)
  then TaskListMembership.ensureGrant (user: profile.user, context: list, role)
```

**Notes**: `: (category: list)` renames an output the way `(name: key)` binds
an input (I11); the draft shows renaming only for inputs. The role is read
once, before the `for each`; the original read it per profile, with the same
result. `ensureGrant`'s `RoleNotFound` cannot happen: one warning (I7).
`ExtendedTaskListAdmitsItsMembers` is this reaction again on
`TaskLists.renameCategory` (no `when A or B`).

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
reaction PurgeRemovesLeafNodeOfMissingPost
  when Trashing.purge (item)
  where no Posting.getPost (post: item)
  node = Conversing.getNodeByItem (item)
  where not Conversing.hasChildren (node)
  then Conversing.remove (node)

reaction PurgeClearsCoreForumState
  when Trashing.purge (item)
  then
    if exists Posting.getPost (post: item)
      Posting.delete (post: item)
    Formatting.clear (target: item)
    Linking.clearLinks (source: item)
    Linking.clearBacklinks (target: item)
    Flagging.clearTarget (target: item)
    if Locking.isLocked (target: item)
      Locking.unlock (target: item)
    Tracking.unregister (item)

reaction PurgeUnlocksRootConversation
  when Trashing.purge (item)
  conversation = rootConversationOf (item)
  where Locking.isLocked (target: conversation)
  then Locking.unlock (target: conversation)

view rootConversationOf (item) : optional (conversation)
  node = Conversing.getNodeByItem (item)
  where no Conversing.parentOf (node)
  conversation = Conversing.getConversation (node)
```

**Notes**: `if` blocks handle the two branches whose condition is a plain
lookup (`post`, `item-lock`), so most of the original stays one reaction. The
other two branches (`conversation-lock`, `leaf-node`) each need a looked-up
value (`node`, `conversation`) and also a condition on it. A body has no
conditional binding: `otherwise none` keeps an absent value, but nothing
tests it, and `exists` takes a lookup, not a name. So each became its own
reaction with a declarative head. **Expresses badly**: one reaction became
three, which costs:

- *Order is now load-bearing.* purge.md: "If Posting is already absent, it
  asks Conversing to remove a leaf node; otherwise successful Posting deletion
  delegates that request to ordinary post cleanup." The leaf-node reaction
  must read the state before the main one deletes the post, so it is declared
  first (reactions run in declaration order, section 9). Run second, it would
  also fire after the delete; R9's reaction would already have removed the
  node, so the result is the same, but nothing in the text says why the order
  was chosen.
- *A build warning*: `PurgeClearsCoreForumState` and
  `PurgeUnlocksRootConversation` both write Locking on `Trashing.purge`. The
  split causes it; the two writes touch different targets.
- `Posting.delete`'s `PostNotFound` and `Locking.unlock`'s `TargetNotLocked`
  cannot happen under their `if`, but are unhandled: two more warnings (I7).

`rootConversationOf` is new; R11 uses it too. In the original, the
condition `Locking._isLocked(...).is({ locked: true })` and the action in
each branch are the same as here.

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

reaction DeletedPostRemovesLeafNode
  when Posting.delete (post)
  node = Conversing.getNodeByItem (item: post)
  where not Conversing.hasChildren (node)
  then Conversing.remove (node)
```

**Notes**: The same gap as R8: the `leaf-node` branch binds `node` and tests
it, so it is a second reaction. Declared after the first, it runs last, as the
original sibling did. It cannot go in the first reaction's head: a post with
no node (a submission artifact) would then lose all eight clears. The eight
clears refuse nothing. Taking `post` from the input instead of the output
changes nothing.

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

**Notes**: Both branches fit in one body: an `if` and a `for each` block. The
chained `.is({ question }).is.not({ question: item })` becomes
`where question != item`. `Resolving.clear`'s `ResolutionNotFound` cannot
happen in either block (both read the resolution first): two warnings (I7).
This is where v1 clearly improves on the earlier candidate, which had to drop
the first condition and absorb the refusal instead.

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

**Notes**: The three-read chain is the view `rootConversationOf` from R8,
which R8's root unlock also uses. Inlined, it is the same three head lines
as the view's body. No change in meaning.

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
-- No reaction. Every request with a session starts with
--   user = activeUser (session) otherwise Unauthorized
-- and activeUser (V1) has no row for an unknown or expired session.
```

**Notes**: **Cannot express**: v1 has no trigger on requests and no reaction
that answers one (draft question 4). The rejection moves into each request's
first line. `Sessioning._getUser` without `at` already reads an expired
session as absent (it uses the concept's clock), so the answers are the same.
What is lost is the write: the original ended an expired session
(`Sessioning.end`); nothing does now. Small change: if `Sessioning.end`
refused, the original never answered; now the request answers `Unauthorized`.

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

**Notes**: One reaction, as in the original; the earlier candidate needed two
(no `or`, no `in`). `Everyone` and `Targets` are values: Assigning's
audience is a fixed set ("The assignment audience must be EVERYONE or
TARGETS"), so Assigning would declare it as a classification instead of
`String`. Grouping with parentheses is (I4); a student without a section is
not `in targets` (I6). `AssignmentNotFound` and `AssignmentNotPublished`
cannot happen right after a publish: two warnings (I7).
`ReleaseAlreadyExists` stays handled: it means "already done", and the
original stopped silently on it.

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

**Notes**: The literal in the original's trigger (`.responds({ kind: "STAFF" })`)
is a `where` line (I11). `Staff` is a value: seats are `STUDENT` or `STAFF`
(Rostering's code defaults a row's kind to `"STUDENT"`), so Rostering would
declare seat kind as a classification. `grant`'s two refusals cannot happen
(role just ensured; not held, checked above): two warnings (I7).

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

**Notes**: The original's implicit join (`role` written twice) is now an
explicit membership test, `role in <many query>` (I1 makes the one-column
query a list of roles). Clearer than both the original and the earlier
candidate's loop. `GrantNotFound` cannot happen: one warning (I7).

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

**Notes**: `now(at)` becomes `now`, one instant per flow. The original
matched `assignee: user` by reusing a name; it is written as `=` here.
`assignee` is nullable; an unassigned task compares unequal (I6). `Open` is a
value: Tasking's state is a fixed set (open, done, canceled). `TaskNotFound`
and `TaskCanceled` cannot happen for an open task: two warnings (I7).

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

**Notes**: The first line replaces the guard R12 (see there). Header inputs
are required by default, which is the original's input contract. A
`ProfileNotFound` refusal answers its own code, as before.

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

**Notes**: Three disjoint branches became one path with two exits, in the
original's precedence (forbidden before missing). `mayNotModerate` is gone.
`exists` replaces the earlier candidate's unused binding. `ItemAlreadyTrashed`
answers its own code, as before.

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
  started = Conversing.start (item: post, at: now)
  answer (post, conversation: started.conversation, node: started.node)
```

**Notes**: `start` has two outputs, so `started` is a row (section 6) and
the answer names each field (I5). The earlier candidate's
`(conversation, node) = ...` read better; v1 has no destructuring. Meaning
change: threads.md says a refusal after Posting creation "can leave an
unplaced post"; in v1 a refusal fails the request and the post rolls back
too. (`ItemAlreadyInConversation` cannot happen for a new post.)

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

**Notes**: Each condition is said once; the three branches repeated
`activeUser` and `_getConversation`. The lock test is one line (I1). No change
in meaning. The flow tree would also list the errors reactions can cause here
(R2's `ItemAlreadyRegistered`), as Commons' wire type does.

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

view thePost (post) : one
  p = Posting.getPost (post)
  rendered = Formatting.getRendered (target: post)
  select (author: p.author, content: p.content, createdAt: p.createdAt, editedAt: p.editedAt, rendered)
```

**Notes**: `notReadable` (two alternatives) is gone; the `otherwise` on the
check replaces it. `readable` reuses `intact`. `answer (post: thePost (post))`
nests a view's row in the answer (I5). The former becomes a `: one` view; if a
post has no rendered text, the case drops and a `: one` view with no case is
a fault (I8), which is my guess at the original's broken promise.
**Expresses badly**: the `select` must repeat every column of `getPost`
(`author: p.author, ...`), a 100-character line; the earlier candidate's
`(author, content, createdAt, editedAt) = Posting.getPost (post)` said it
once. v1 has no way to pass a row's columns through.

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
request acceptInvitation (invitation, temporaryPassword, username, password, displayName) at "/auth/accept-invitation"
  email = Inviting.verify (invitation, credential: temporaryPassword, channel: "email").address
  user = Authenticating.register (username, password, email)
  Profiling.createProfile (user, displayName, email)
  Inviting.claim (invitation, credential: temporaryPassword, user)
  answer (user)
```

**Notes**: No `check`: every failure is a refusal (`InvitationInvalid`,
`UsernameTaken`, `ProfileAlreadyExists`, ...), and each answers its own code.
`.address` on an action call is my reading: section 6 makes a two-output
action a row, and section 7 lets `.field` select from a one-row result. It
replaces the original's `.responds({ address: email })`. Meaning change:
auth.md says a failure after `register` leaves the new account in place; in
v1 it rolls back. The header is 117 characters (I13). `"email"` stays a
string: Inviting does not interpret channels.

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

**Notes**: `requireCapability`'s `Forbidden` answers the request. `dropSeat`
returns the seat it was given, so the answer uses the input; the original
renamed the output (`seat: dropped`) to the same value. The v1 idiom would be
`check mayManageRoster (user) otherwise Forbidden`, with no action recorded.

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
request registerInitialAdmin (setupSecret, username, password, displayName, email) at "/setup/register-admin"
  check setupSecretMatches (secret: setupSecret) otherwise Unauthorized
  check Authenticating.getUserCount () = 0 otherwise Conflict
  user = Authenticating.register (username, password, email)
  Profiling.createProfile (user, displayName, email)
  answer (user)
```

**Notes**: Three branches built from hand-made complements
(`is.among(valid, [true])` against `[false]`) became two checks. A Flag
computation is a condition (I1). The administrator role comes from R3,
reacting to `register`. The header is 110 characters (I13).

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

**Notes**: 46 lines became 9, close to the draft's own `deletePost`. The
original branches were disjoint, so checking in this order gives the same
answers. One change: for a post with no conversation node (a submission
artifact) no original branch matched and the request timed out (posts.md);
v1 requires every path to answer, and I chose `NotFound` (allowing the
delete is the other option). R9's two reactions do the cleanup.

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

**Notes**: Six branches became five lines, now with `or`. `isActiveStudent`
and `theLatestSubmission` only wrapped one query each, so they are inlined.
`otherwise none` answers a missing submission as an absent field; the
original answered `submission: null`. Whether an absent answer field goes on
the wire as `null` or as a missing key is not said (eight Commons endpoints
answer `null`). The request is named `latestSubmission`, not `latest`,
because requests and variables share lowerCamel and `latest` is the
variable. The original's `latest-hidden` and `latest-missing` branches could
both match; here the first failing check answers, once.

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

**Notes**: The draft's `signedInUser` with Commons' names. Each caller decides
what no row means (`otherwise Unauthorized` in a request; a reaction head
simply does not apply). `getUser` without `at` uses Sessioning's own clock,
as before.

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

**Notes**: The two alternative `where` blocks become one `or`. Written as a
single `where`, the line is 150 characters; there is no line continuation
(I13), so the two flags are bound first. `mayNotModerate` is gone: callers
write `check mayModerate (user) otherwise Forbidden`. Commons has 17 such
negated twins, used 142 times. The capability names stay strings: Roling
stores any string. The draft's own `capability: Moderate` assumes a Roling
with a fixed capability set, which Commons' Roling is not.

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
view otherUsersMentionedIn (post) : many
  author = Posting.getPost (post).author
  for each handle in Posting.getMentions (post)
  user = Authenticating.getByUsername (username: handle)
  where user != author
  select (user)
```

**Notes**: A many view, as the draft now allows. A handle with no account
drops that row (I3), as before. The rows have one field, so R5 iterates them
as users (I1, I10). `: many (user)` would mirror `: optional (user)`, but the
draft defines that shorthand only for `optional`, so I wrote `select (user)`.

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
view theGradebook () : one
  select
    items: Itemizing.getItems ()
    learners: gradebookLearners ()

view gradebookLearners () : many
  for each s in Rostering.getActiveStudents ()
  order by s.rosterName
  select
    learner: s.user
    rosterName: s.rosterName
    email: s.email
    section: s.section
    cells: gradebookCells (learner: s.user)

view gradebookCells (learner) : many
  for each i in Itemizing.getItems ()
  g = Grading.getGrade (learner, item: i.item) otherwise none
  select (item: i.item, grade: g.grade, score: g.score, status: g.status)
```

**Notes**: Same response, field for field, which neither the earlier
candidate (no sort, extra columns) managed. `items` is the query itself: its
columns are exactly the former's fields. `whether(...)` becomes
`otherwise none`, and `g.grade` of an absent `g` is absent (I6). Ascending is
the default (I12). **Expresses badly**: the nested lists need two helper
views, because a comprehension `(for each ... select ...)` has no `order by`
and fields that need their own bindings (`g`) cannot sit inside one. One
former became three views.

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
view theHomeFeedByActivity () : many
  for each c in Conversing.getConversationsByLastActivity ()
  where intact (item: c.item)
  post = thePostSummaryOf (item: c.item)
  select
    conversation: c.conversation
    root: c.root
    item: c.item
    createdAt: c.createdAt
    category: Categorizing.getHome (item: c.item) otherwise none
    tags: Tagging.getTags (target: c.item)
    locked: Locking.isLocked (target: c.conversation)
    resolved: Resolving.isResolved (question: c.item)
    post
    include theThreadStatsOf (conversation: c.conversation)

view thePostSummaryOf (item) : optional
  p = Posting.getPost (post: item)
  select (author: p.author, content: p.content, createdAt: p.createdAt, editedAt: p.editedAt)

view publicThreadPosts (conversation) : many
  for each t in Conversing.getThread (conversation)
  where intact (item: t.item)
  p = Posting.getPost (post: t.item)
  select (node: t.node, item: t.item, author: p.author, createdAt: p.createdAt)

view theThreadStatsOf (conversation) : one
  posts = publicThreadPosts (conversation)
  select
    replyCount: count (for each p in posts where exists Conversing.parentOf (node: p.node))
    lastActivityAt: max (for each p in posts select p.createdAt)
    participants: distinct (for each p in posts select p.author)
```

**Notes**: Every piece has a form now: the row filter (`where intact`), the
optional category, the nested tag list (the query's columns are exactly
`tag, name`), the former as a field (`post`), the splice (`include`), the
filtered count, and `distinct`. The draft's `homeFeed` and `threadStats`
are modeled on this example. Meaning: a conversation whose root post is gone
drops (the `post` binding, I3), which is what feed.md says. `arranged
descending, first` becomes `max`; on a thread with no public posts the
original's `first` gave no value, and what `max` of an empty list gives is not
said. **Expresses badly**: `thePostSummaryOf` and `publicThreadPosts` spell
out every column again (the Q5 gap), and the field list `conversation:
c.conversation, root: c.root, ...` repeats each name.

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
view theTaskList (list, at) : optional
  detail = TaskLists.getCategoryDetail (category: list)
  profiles = Profiling.getProfilesOf (users: taskListMembers (key: detail.name))
  holders = TaskListMembership.getHoldersOfRoleNamed (context: list, name: taskListMemberRole)
  tasks = TaskLists.getItems (category: list)
  select
    list
    title: detail.description
    members: (for each p in profiles select (user: p.user, displayName: p.displayName))
    present: (for each u in holders select (user: u))
    openTasks: count (for each t in tasks where Tasking.getTask (task: t, at).state = Open)
```

**Notes**: Same response shape. The list of profiles is bound first, so the
comprehension fits on a line (I13). Row selects in comprehensions are (I9).
`present` needs `select (user: u)`: by (I1) the one-column query is a list of
users, while the original answered `[{ user }]` rows. A missing task, or one
whose state is not `Open`, does not count (I6). `Open` is a Tasking value.
`list` is both an input and a field. A missing category gives no row, as the
original's `.optional()` did.

---

## What v1 showed

Requests read best: every exit is on its own line, `or` and `exists` remove
the double negations, and the Commons allow/deny pairs disappear. Reactions
whose conditions all come before one action (R2, R11, R14, R15, R16) read line
for line, and `if` blocks rescue R10 and most of R8. Views now say everything
the Commons formers said, often at the cost of spelling out columns. The weak
spots are a conditional branch that needs a looked-up value, work that must
not roll back with the flow, and the per-request session guard.

### 1. What v1 could not express, or expressed only by a workaround

1. **A conditional branch that needs a looked-up value** (R8, R9). A body has
   no conditional binding: `otherwise none` keeps an absent value that
   nothing can test, and `exists` takes a lookup, not a name. Each such branch
   became its own reaction: R8 became three, R9 two. The split makes
   declaration order load-bearing (R8's leaf-node reaction must run before the
   delete) and trips the "two reactions write the same concept" warning (R8,
   Locking). *Suggestion:* `if node = Conversing.getNodeByItem (item: post)`,
   a block that runs only when the lookup has a row and binds the name for the
   block.
2. **The guard on every request** (R12). There is no trigger on requests, so
   expired sessions are no longer ended; the rejection itself moves into each
   request's `activeUser` line. *Suggestion:* let Sessioning end expired
   sessions on a timer, and record that choice under draft question 4.
3. **Work that must not roll back the flow** (R6). A fault in
   `notificationMailText` rolls back the notification and the request that
   caused it; notifications.md says a rendering fault, queue refusal, or SMTP
   failure "cannot retract" the inbox entry. `on Code: ignore` covers the
   refusal, but nothing covers a fault. *Suggestion:* an after-commit reaction
   (`when ... committed`) for outbox work, whose failure cannot undo the flow.
4. **One body for two triggers** (R3 with `BootstrapAdminOnLogin`; R7 with
   `ExtendedTaskListAdmitsItsMembers`): still written twice, as in the
   original. *Suggestion:* `when A (...) or B (...)`, each binding the same
   names.
5. **Passing a row's columns through** (Q5 `thePost`; F2 `thePostSummaryOf`,
   `publicThreadPosts`, and the feed row itself). `select` must repeat every
   column as `author: p.author, ...`. *Suggestion:* allow `include p` for a
   row value, as `include` already works for a view.
6. **Sorting, or per-row bindings, inside a nested list** (F1). A
   comprehension has no `order by` and no bindings, so the sorted learners and
   the cells with an optional grade became helper views; one former became
   three views. *Suggestion:* allow `order by` (and bindings) inside a
   comprehension, or name helper views as the idiom.
7. **Taking apart an action's several outputs** (Q3). `started =
   Conversing.start (...)` then `started.conversation`, `started.node`.
   *Suggestion:* `(conversation, node) = Conversing.start (...)`.
8. **Refusals that cannot happen** (R2, R3, R7, R8, R10, R13, R14, R15, R16).
   Leaving them unhandled is right (the default fails the flow, which is what
   a bug should do), but it draws 15 build warnings across these nine
   reactions, many for refusals ruled out by the line above (`if
   Locking.isLocked` then `Locking.unlock`). *Suggestion:* list unhandled
   reaction refusals in each request's flow tree instead of warning.
9. **Answering `null`** (Q10; eight Commons endpoints). `otherwise none` gives
   an absent answer field, but the draft does not say whether the client sees
   `null` or a missing key. *Suggestion:* state that an absent field is sent as
   `null` and typed `T | null` in the generated client.
10. **Long lines** (shared constants at 150 characters, R6, Q6, Q8, V2). There
    is no line continuation; V2 had to bind two names just to stay readable.
    *Suggestion:* a line continues while a parenthesis or bracket is open.
11. **Keeping earlier writes when a later action refuses** (Q3, Q6). threads.md
    and auth.md describe the original keeping the new post or account after a
    later refusal. v1 always rolls back, which I think is better, but it can't
    say the original. *Suggestion:* only if wanted, `on Code: answer error
    Code` under a call.
12. **Classification values on `String` fields** (R13 `Everyone`/`Targets`,
    R14 and R15 `Staff`, R16 and F3 `Open`). This is a concept change, not a
    language one: Assigning, Rostering, and Tasking would declare
    classifications. The draft's own `kind: NewComment` and
    `capability: Moderate` assume the same of Notifying and Roling, which in
    Commons take any string; I left those as strings.

### 2. Rules that were ambiguous or that I had to interpret

- "`.field` selects from a one-row result. A many-row query is a list."
  (section 7). It does not say what a **one-column** result is. I read it as
  the value (I1), as section 6 says for actions and the draft's examples
  assume (`where Roling.has (...)`, `for each watcher in
  Subscribing.subscribers (...)`). Consequence: a one-column list field
  answers bare values, so F3's `present` needed `select (user: u)` to keep
  the original's `[{ user }]` rows.
- "`name = lookup otherwise none` | the value may be absent; using it where a
  value is required is a type error" (section 6). It does not say whether
  `.field` of an absent value, or `=` and `in` on one, are allowed. I read them
  as absent and false (I6) for F1's grade cells, F3's tasks, R13's
  `student.section`, and R16's nullable `assignee`.
- "Its inputs are bound by name; outputs after the colon. Only the parts used
  are written." (section 3). I read `: (category: list)` as renaming an
  output like an argument (R7, R15), `()` as "no inputs used" (R3, R15), and a
  literal as not allowed (I11): `.responds({ kind: "STAFF" })` became
  `where kind = Staff` (R14, R15).
- "`name = expression` binds a value. If the expression is a lookup with no
  row, the reaction does not apply." (section 3). I read "lookup" to include
  a view with no row, a computation, and `.field` of a lookup, even nested
  (`Posting.getPost (post: Conversing.getItem (node: parent)).author`, R4)
  (I3).
- "`where <condition>` keeps only the cases where it holds." I read several
  `where` lines as `and`, and head lines in any order, each seeing the names
  above it (I2).
- "`name = lookup otherwise Code` | a lookup that may find nothing; in a
  request, `Code` fails it" and "`check condition otherwise Code` | in a
  request" (section 6). Neither says what they mean in a **reaction body**,
  nor what a body's `name = lookup` without `otherwise` does when there is no
  row. I avoided all three in reaction bodies; that is part of why item 1 of
  the gap list splits reactions.
- "A binding whose lookup has no row drops the case; `otherwise none` keeps
  it with the field absent." (section 5). Not said: what a `: one` view does
  when no case remains. I read it as a fault (I8), for Q5's `thePost`.
- "`select` lists the fields of each row: `name: expression`, or a bare
  name." and "`(for each x in <list> where <c> select <e>)` is a list"
  (section 5). Whether `<e>` may be a row `(a: x, b: y)`: I read yes (I9), in
  F3. Whether a `: many` view is a list like a many query: I read yes (I10),
  in R5, F2.
- "`: optional (user)` is shorthand for one optional value named `user`"
  (section 5). There is no `: many (user)`; I wrote `: many` with
  `select (user)` (V3).
- "`answer (fields)` or `answer <view call>`" (section 4). I read the fields
  as `select` fields, `name: expression` included (I5): `answer (post:
  thePost (post))` (Q5), `answer (submission: latest)` (Q10).
- "`order by p.createdAt descending`" (section 5). The default direction is
  not stated; I read ascending (I12), in F1.
- Grouping: section 7 lists `and`, `or`, `not` but not parentheses. I used
  `a or (b and c)` (I4), in R13.
- "`x in <list>`" (section 7). I read `<list>` to include a set-valued output
  (`targets: Sections`, R13) and a many-row query (R15).
- "requests, views, computations, constants, and variables are `lowerCamel`"
  (section 2). Whether these share one namespace is not said. I avoided
  clashes: `Latest` became `latestSubmission`, since `latest` is a variable
  (Q10).
- "without it the server derives one from the name" (section 4). The
  derivation is not given, so every request keeps its Commons path with `at`.
- "The build warns about refusals a reaction leaves unhandled" (section 6).
  I read that a guard (`if`, `where`) does not silence the warning (I7).
- "in a fixed order (the order of their files, then of their declarations)"
  (section 9). File order is not defined (alphabetical? the application
  file?). R8 relies only on declaration order within one file.
- "The build warns when two reactions on the same action write to the same
  concept" (section 9). I read "write" as their own action calls, not writes
  by reactions they set off; otherwise every purge reaction would warn through
  R9's cascade.
- "classification values (`Draft`, resolved by the expected type)"
  (section 7). This works only if the concept declares a classification. On
  a `String` field the build cannot resolve `Staff`; see gap 12.

### 3. Where v1 reads worse than the earlier candidate

- **R9**: two reactions instead of one. The earlier candidate's
  `otherwise skip` ended the reaction, which worked because the conditional
  branch came last; v1 has no such exit from a body.
- **R8**: still three reactions, now with a declaration-order dependence and a
  same-concept warning. The `if` blocks do read better than the candidate's
  absorbed refusals.
- **Q3**: `started.conversation, started.node` instead of
  `(conversation, node) = Conversing.start (...)`.
- **Q5, F2**: `select (author: p.author, content: p.content, ...)` instead of
  `(author, content, createdAt, editedAt) = Posting.getPost (post)`; the
  column names appear twice.
- **F1**: three views instead of one read. The candidate's version was
  shorter but wrong (no sort, extra columns), so this is cost, not loss.
- **F3**: `present: (for each u in holders select (user: u))` instead of
  `present: each holder in ...`, because a one-column list answers bare
  values (I1).
- **Reactions with several steps** (R1, R9, R10): `then` plus a block adds a
  line and an indentation level compared with the candidate's flat list.
- **Refusals in reactions**: mixed. v1 writes fewer handlers (the
  candidate's `on X: fail` lines for impossible refusals are gone), but the
  same refusals now draw 15 build warnings that the text cannot silence.

### 4. Line counts

Counted as lines inside code blocks: Before is the quoted TypeScript (helpers
included); After leaves out blank lines and `--` comments.

| Group | Before | After |
| --- | ---: | ---: |
| Reactions R1–R16 | 240 | 127 |
| Requests Q1–Q10 | 233 | 65 |
| Views V1–V3 | 29 | 12 |
| Formers F1–F3 | 130 | 57 |
| Shared declarations | — | 12 |
| **Total** | **632** | **273** |

The earlier candidate had about 280 lines for the same examples, with several
of them marked as not expressible. v1 is about the same length while
expressing almost everything (the gaps above), and it is the first version
whose F1–F3 answer the original's response shapes.
