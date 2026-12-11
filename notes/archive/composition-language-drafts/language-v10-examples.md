# Commons compositions in the composition language (v10)

This file shows the composition language, draft v10 (`language-v10.md`), at
work on a real application. It takes 32 compositions from Commons, the
course-forum app (`~/Dev/commons/src/compositions/`), and rewrites each one.
The examples cover every construct Commons uses: reactions with fan-out and
cascades, requests with permission checks and refusals, views, and the
"formers" that shape responses.

## How to read it

Each example has four parts:

- **A sentence** on what the composition does.
- **Before:** the original, quoted exactly from Commons, in the TypeScript
  language it was written in (helpers it uses are quoted too).
- **After:** the same composition in v10.
- **Notes:** what to notice. For a **reaction**, the Notes also give the
  build's warnings about sibling order (section 9 of the draft) and the
  refusals that would be **faults** if they happened: a reaction calls them
  without a handler because its `where` section or an `if` rules them out.
  For a **request**, the Notes say whether every answer matches the original.

The examples are grouped as in Commons: reactions (R1–R16), requests
(Q1–Q10), views (V1–V3), and formers (F1–F3), which are now views too.

**In short.** A reaction reads in three sections: `when` the trigger,
`where` what decides whether and for which cases it applies, and `then`
what it does. Every request answers as the original did, for every input a
Commons client sends. There are two exceptions, both where the original had
no defined answer (Q5, Q9). Only one reaction draws a warning (R3), and it is
a false alarm. The 32 examples take 632 lines in the original and
256 in v10, plus 40 lines of shared declarations.
The last section lists what remains open and where v10 reads differently from
v9.

## Conventions

- **Words.** `=` only names a value; `is` and `is not` compare; `each`
  describes cases in a `where` section or a view body; `for each` is a loop
  in steps (and inside a list expression).
- **Parentheses.** A name and its parentheses are written together, in
  calls, triggers, and declarations (`Posting.getPost(post).author`,
  `when Trashing.purge(item)`, `request deletePost(session, post)`,
  `count(for each …)`); keywords keep their space (`answer (post)`,
  `: many (…)`, `not (…)`).
- **Names.** Queries drop the leading `_` and keep their Commons names
  (`_getPost` is `Posting.getPost`). Error codes are UpperCamel (`NOT_FOUND`
  is `NotFound`).
- **Values.** Where a concept has a fixed set of values, a string becomes a
  classification value: Assigning's audience (`Everyone`, `Targets`),
  Rostering's seat kind (`Staff`), Tasking's state (`Open`). Those concepts
  would declare the classification. Notification kinds, the invitation
  channel, capabilities, and role names stay strings: their concepts store
  any string the application passes.
- **Paths.** Requests keep their Commons paths with `at "/..."`.
- **Sessions** are token values, as in the repo's
  `concepts/examples/Sessioning.concept`; Commons' Sessioning keeps its query
  names (`getUser`, `isExpired`) with a token for `session`.
- **Siblings are app-wide.** A reaction's warnings were checked against every
  Commons reaction on the same trigger, not only the 32 here: `Trashing.purge`
  has ten, `Conversing.reply` four, and so on.

## The application around the examples

These declarations are shared by several examples. `activeUser` is V1;
`rootConversationOf` is with R8.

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

computation notificationMailText(notification: Notifying.Notification) : (text: String)
computation notificationMailHtml(notification: Notifying.Notification) : (html: String)
computation setupSecretMatches(secret: String) : (matches: Flag)
computation taskListMembers(key: String) : (members: set of Authenticating.User)

view intact(item)
  not Trashing.isTrashed(item)
```

`setupSecretMatches` reads the setup secret from configuration the
application gives it at startup, which v10 now allows a computation.

**The forum is an identity.** Commons grants course-wide roles "in the forum",
passing the string `"forum"` where Roling expects a context, and its
application file binds that context to conversations. With identities only,
a string cannot stand in for one. A small concept owns the forum, and the
startup flow makes sure it exists:

```text
-- Hosting.concept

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
  ensureForum()
    creates a forum and makes it home, unless there is a home already

queries
  forum() : (Forum)
```

```text
-- app.sync (the lines that concern these examples)
concepts
  Hosting
  Roling [User = Authenticating.User, Context = Hosting.Forum or Conversing.Conversation]
  Pinning [Item = Posting.Post, Scope = Hosting.Forum or Conversing.Conversation]
  Roling as TaskListMembership [User = Authenticating.User, Context = TaskLists.Category]

-- startup.sync
reaction StartedEnsuresForum
  when started
  then Hosting.ensureForum()
```

The startup flow runs on every start, before any request. `ensureForum` does
nothing once the forum exists, so restarts are safe, and `Home` is a plain
singleton, so a start that made no forum fails. `Hosting.forum()` promises
a row, so it can be passed straight as an argument:
`context: Hosting.forum()`. This covers every forum-wide check in these
examples. Commons' public roles API, which lets an administrator grant a
role in any context key, is a separate design question (the access sweep,
section 2.5) and is not part of these 32.

---

## Reactions

The `where` section decides, looking at the state right after the trigger;
`then` acts. All sibling `where` sections are read before any sibling
`then` runs.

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
  when Posting.create(content) : (post)
  then
    Formatting.setSource(target: post, source: content)
    Linking.setLinksFrom(source: post, content)
```

**Notes**: Nothing to decide, so no `where`. The original's two named siblings
become two steps, run in order; neither reads what the other writes.
**Warnings:** none. **Would fault:** none (neither action refuses).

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
  when Conversing.reply(item) : (node)
  where conversation = Conversing.getConversation(node)
  then Tracking.register(item, scope: conversation)
```

**Notes**: Line for line. A node without a conversation leaves the case out,
as the original's `where` did. **Warnings:** none. **Would fault:**
`ItemAlreadyRegistered`. Only placement registers an item, and a reply
refuses an item already placed. Because it is a fault, not an answer code, it
is not among `/threads/reply`'s client errors.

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
  when Authenticating.register() : (user) or Authenticating.authenticate() : (user)
  where
    Authenticating.getUserCount() is 1
    not Roling.hasCapabilityHolder(context: Hosting.forum(), capability: "administer")
  then
    role = Roling.ensureRole(name: adminRole, capabilities: initialAdminCapabilities)
    Roling.grant(user, context: Hosting.forum(), role)
```

**Notes**: One reaction with two triggers replaces Commons'
`BootstrapAdminOnRegister` and `BootstrapAdminOnLogin` (`access/auth.ts`,
lines 30–44), whose bodies were identical. Each `.is({ field: literal })`
test is one line of the `where` section. **Warning (on `authenticate`):**
this `where` reads Roling, this `then` acts on Roling, and the sibling
`RepairInitialAdminRosterBootstrapOnLogin` writes Roling. It is a false
alarm: that sibling applies only to a user who already holds `administer`,
and this one only when nobody does, so they never both apply. **Would
fault:** `RoleNotFound` (the role was just ensured) and `GrantAlreadyExists`
(nobody holds `administer`, so nobody holds this role).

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
  when Conversing.reply(item, parent, at)
  where
    conversation = Conversing.getConversation(node: parent)
    replyAuthor = Posting.getPost(post: item).author
    parentAuthor = Posting.getPost(post: Conversing.getItem(node: parent)).author
    each subscriber in Subscribing.getSubscribers(target: conversation)
    username = Authenticating.getById(user: subscriber).username
    subscriber is not replyAuthor and subscriber is not parentAuthor
    not Posting.isMentioned(post: item, handle: username)
  then Notifying.notify(recipient: subscriber, kind: "followed_reply", subject: item,
                        link: item, at)
```

**Notes**: The `where` section reads as a description: each subscriber of the
conversation, with an account, who is neither author and is not mentioned.
The facts that do not depend on the subscriber come first, so they are read
once. `getItem` sits inside `getPost`'s argument; in a `where` section, a
missing argument makes the call find nothing, so a parent without an item
leaves the case out, as the original did. The subscriber's username is named
in the `where` section, so a subscriber without an account is left out, as
the original's `isNotMentionedIn` required. Every value compared with
`is not` is named there, so none can be missing. **Warnings:** none. Two
siblings, `ReplyNotifiesParentAuthor` and `ReplyMentionsNotify`, also write
Notifying, but each adds its own notifications, which cannot conflict.
**Would fault:** none.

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
  when Posting.edit(post, at)
  where
    each mentioned in otherUsersMentionedIn(post)
    not Notifying.hasFor(user: mentioned, subject: post)
  then Notifying.notify(recipient: mentioned, kind: "mention", subject: post, link: post, at)
```

**Notes**: The view `isNotYetNotifiedAbout` only wrapped one query, so the
query is inlined. `otherUsersMentionedIn` is V3. **Warnings:** none; no
sibling on `Posting.edit` writes Notifying. **Would fault:** none.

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
  after Notifying.notify(recipient, at) : (notification)
  where email = Authenticating.getById(user: recipient).email
  then
    text = notificationMailText(notification)
    html = notificationMailHtml(notification)
    Mailing.enqueue(key: notification, recipient: email,
                    subject: "New Commons notification", text, html, at)
```

**Notes**: Only the address decides whether the reaction applies, so only it
is in `where`. The rendered text and HTML are named in `then`, as steps.
`after` runs the reaction in its own flow once the notification has
committed, which is what Commons' design asks: "a missing account email,
rendering fault, queue refusal, or later SMTP failure cannot retract" the
inbox entry. The run is recorded with the notification's commit and ends
**done** or **failed**. A failure is logged with a trace id, never retried,
and never part of the request's answer. `at` is the trigger's instant,
passed on explicitly. **Warnings:** none. **Would fault:**
`MailRecipientInvalid`, in the `after` flow, so it marks the run failed and
the notification stays. Authenticating validates addresses at registration,
so this means a broken assumption.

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
  when TaskLists.ensureCategory(name: key) : (category: list)
    or TaskLists.renameCategory(name: key) : (category: list)
  where
    role = TaskListMembership.getRoleByName(name: taskListMemberRole)
    each profile in Profiling.getProfilesOf(users: taskListMembers(key))
  then TaskListMembership.ensureGrant(user: profile.user, context: list, role)
```

**Notes**: One reaction replaces `OpenedTaskListAdmitsItsMembers` and its twin
`ExtendedTaskListAdmitsItsMembers` (`tasks/lists.ts`, lines 86–94). The role
is read once, before the `each`. The computation is passed straight as an
argument, since it is never missing. **Warnings:** none. **Would fault:**
`RoleNotFound` (the role was found in `where`).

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
  when Trashing.purge(item)
  then
    if conversation = rootConversationOf(item) where Locking.isLocked(target: conversation)
      Locking.unlock(target: conversation)
    if Locking.isLocked(target: item)
      Locking.unlock(target: item)
    Formatting.clear(target: item)
    Linking.clearLinks(source: item)
    Linking.clearBacklinks(target: item)
    Flagging.clearTarget(target: item)
    Tracking.unregister(item)
    if exists Posting.getPost(post: item)
      Posting.delete(post: item)
    else if node = Conversing.getNodeByItem(item) where not Conversing.hasChildren(node)
      Conversing.remove(node)

view rootConversationOf(item) : optional (conversation)
  node = Conversing.getNodeByItem(item)
  no Conversing.parentOf(node)
  conversation = Conversing.getConversation(node)
```

**Notes**: The longest reaction in Commons, and one reaction again. Every
branch has its own condition, so the decisions sit on `if` lines inside
`then`, not in `where`. The last `if ... else if` states Commons' purge rule
directly: "If Posting is already absent, it asks Conversing to remove a leaf
node; otherwise successful Posting deletion delegates that request to
ordinary post cleanup." **The delete is the last step on purpose.** It sets
off R9, which removes a reply-less root's node; after that,
`rootConversationOf` would find nothing. Placed first, as in the original,
the build would warn that a later step reads Conversing after an earlier
step's reactions wrote it. **Warnings:** none. **Flow tree:** through R9,
this reaction clears Bookmarking, Pinning, Reacting, and Tagging, which four
other purge reactions also clear. The flow tree reports these as duplicate
calls. Both remove the same members, so the test-time check does not fault.
**Would fault:** `TargetNotLocked` (each `unlock` is under `isLocked`),
`PostNotFound` (under `exists`), `NodeNotFound` and `NodeHasChildren` (under
`if node = ... where`).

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
  when Posting.delete(post)
  then
    Formatting.clear(target: post)
    Reacting.clearTarget(target: post)
    Pinning.clearItem(item: post)
    Bookmarking.clearItem(item: post)
    Tagging.clearTarget(target: post)
    Tracking.unregister(item: post)
    Linking.clearLinks(source: post)
    Linking.clearBacklinks(target: post)
    if node = Conversing.getNodeByItem(item: post) where not Conversing.hasChildren(node)
      Conversing.remove(node)
```

**Notes**: Step for step with the original. The eight clears take the post as
a parameter (an identity from another concept), which is checked for kind
only, so cleaning up after a deleted post works. **Warnings:** none (no
sibling on `Posting.delete`). **Would fault:** `NodeNotFound` and
`NodeHasChildren`, ruled out by the `if node = ... where`.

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
  when Trashing.purge(item)
  then
    if exists Resolving.getResolution(question: item)
      Resolving.clear(question: item)
    for each question in Resolving.getQuestionsAnswered(answer: item) where question is not item
      Resolving.clear(question)
```

**Notes**: Two independent branches, so they are steps: an `if` and a loop
(`for each`, a block in steps). The original's chained
`.is({ question }).is.not({ question: item })` becomes
`question is not item`. The loop's list is read once, before its first step.
**Warnings:** none. **Would fault:** `ResolutionNotFound` (each `clear`
follows a read of the resolution).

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
  when Trashing.purge(item)
  where conversation = rootConversationOf(item)
  then Subscribing.clearTarget(target: conversation)
```

**Notes**: The `where` section finds the conversation right after the purge,
before any sibling's `then` runs, so it finds it even though R8 later deletes
the post (and R9 removes the node). **Warnings:** none. This `where` reads
Conversing, which R8 writes, but this `then` acts on Subscribing. **Would
fault:** none.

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
--   user = activeUser(session) otherwise Unauthorized

-- A request that must also end an expired session at once:
request setDisplayName(session, displayName) at "/profiles/setDisplayName"
  if Sessioning.isExpired(session, at: now)
    Sessioning.end(session)
    commit error Unauthorized
  user = activeUser(session) otherwise Unauthorized
  Profiling.setDisplayName(user, displayName)
  answer (user)
```

**Notes**: The language has no trigger that runs before every request. The
guard's answers move into each request's first line: an unknown or expired
token reads as none in `activeUser` (V1) and answers `Unauthorized`. Ending
an expired session is the one thing the guard did that this line does not.
Where that must happen at once, the request does it, as above:
`commit error` keeps the `Sessioning.end` write and answers `Unauthorized`,
the original's `expired-session` branch. For an unknown token `isExpired` is
false, so the next line answers `Unauthorized`, the original's
`unknown-session` branch. Otherwise a timer ends stale sessions.
`Sessioning.end`'s `SessionNotFound` cannot happen after `isExpired` found
the token.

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
  when Assigning.publish(at) : (assignment, audience, targets)
  where
    each student in Rostering.getActiveStudents()
    audience is Everyone or (audience is Targets and student.section in targets)
  then
    Assigning.assign(assignment, assignee: student.user, at)
      on ReleaseAlreadyExists: ignore
```

**Notes**: One condition replaces the original's two branches. A student
without a section is not `in targets` (a missing value makes `in` false).
`ReleaseAlreadyExists` means "already done", so it is ignored, as the
original ignored it. **Warnings:** none (the sibling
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
  when Rostering.claimSeat(user: claimer) : (kind)
  where
    kind is Staff
    not Roling.holdsRoleNamed(user: claimer, context: Hosting.forum(), name: courseStaffRole)
  then
    role = Roling.ensureRole(name: courseStaffRole, capabilities: staffCapabilities)
    Roling.grant(user: claimer, context: Hosting.forum(), role)
```

**Notes**: The original matched a literal in its trigger
(`.responds({ kind: "STAFF" })`); here it is a line of `where`. **Warnings:**
none (the sibling `ClaimedStudentSeatReceivesPublished` writes Assigning).
**Would fault:** `RoleNotFound` and `GrantAlreadyExists` (role just ensured;
not held, checked in `where`).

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
  when Rostering.dropSeat() : (kind, user: holder)
  where
    kind is Staff
    role = Roling.getRoleByName(name: courseStaffRole)
    role in Roling.getRoles(user: holder, context: Hosting.forum())
  then Roling.revoke(user: holder, context: Hosting.forum(), role)
```

**Notes**: The original joined two reads by writing `role` twice; here the
membership test says it. **Warnings:** none. **Would fault:** `RoleNotFound`
and `GrantNotFound` (the role is among the holder's roles).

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
  when TaskListMembership.revoke(user, context)
  where
    each task in TaskLists.getItems(category: context)
    t = Tasking.getTask(task, at: now)
    t.assignee is user and t.state is Open
  then Tasking.release(task, at: now)
```

**Notes**: The original matched `assignee: user` by reusing a name; here it is
`is`. An unassigned task's `assignee` is missing, so `is` is false.
**Warnings:** none. **Would fault:** `TaskNotFound` and `TaskCanceled` (the
task was found open in `where`).

---

## Requests

A request reads top to bottom; every exit is on the line that causes it.
An action given an identity of its own concept that is not a member refuses
with a generated `<Part>NotFound`, named after the part and answered after
the checks written above it (Q7 relies on this). An identity from another
concept is checked for kind only, so a request checks it itself where the
answer matters (Q2). The flow tree lists any client identity that reaches
another concept's action without such a check; none of these requests has
one.

**Answers.** Every request answers as the original did for every input a
Commons client sends, except in two cases where the original had no defined
answer:

- **Q5:** a post with no rendered text. The original former faulted (an
  internal error); v10 answers `NotFound`. It does not happen in Commons,
  where every post gets a rendering when it is created.
- **Q9:** a post with no conversation node. No original branch matched, so
  the request timed out; v10 answers `NotFound`.

Two differences are outside the answers. A malformed identity, or one of the
wrong kind, answers `BadInput`, where the original treated it as unknown; no
Commons client sends one. And the original's guard ended expired sessions on
every request, while here only a request written as in R12 does. No request
draws a warning.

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
request setDisplayName(session, displayName) at "/profiles/setDisplayName"
  user = activeUser(session) otherwise Unauthorized
  Profiling.setDisplayName(user, displayName)
  answer (user)
```

**Notes**: **Answers as the original:** `Unauthorized` for an unknown or
expired token, `ProfileNotFound` (the action's refusal, let through) without
a profile, `{ user }` on success. R12 shows the same request ending an
expired session.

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
request trashItem(session, item) at "/trash/trash"
  user = activeUser(session) otherwise Unauthorized
  check mayModerate(user) otherwise Forbidden
  check item in Posting.Posts otherwise NotFound
  Trashing.trash(item, by: user, at: now)
  answer (item)
```

**Notes**: The original's three branches (success, forbidden, missing) are one
path with two exits. **Answers as the original**, in its order: a
non-moderator gets `Forbidden` whether or not the post exists; a moderator
asking about a missing post gets `NotFound`; `ItemAlreadyTrashed` is let
through. The membership line is needed. Trashing takes the post as a
parameter, checked for kind only, so without the line it would trash an
identity that is not a post; the flow tree would list that path.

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
request createThread(session, content) at "/threads/create"
  user = activeUser(session) otherwise Unauthorized
  post = Posting.create(author: user, content, at: now)
  (conversation, node) = Conversing.start(item: post, at: now)
  answer (post, conversation, node)
```

**Notes**: **Answers as the original.** If `Conversing.start` refused (it
cannot, for a new post), both would answer its code. The original kept the
new post, while v10 rolls it back, since a flow is one transaction (decided).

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
request replyToThread(session, parent, content) at "/threads/reply"
  user = activeUser(session) otherwise Unauthorized
  conversation = Conversing.getConversation(node: parent) otherwise ParentNodeNotFound
  check not Locking.isLocked(target: conversation) otherwise Forbidden
  post = Posting.create(author: user, content, at: now)
  node = Conversing.reply(item: post, parent, at: now)
  answer (post, node)
```

**Notes**: The original's three branches each repeated the session and
conversation reads; each is said once here. **Answers as the original:**
`ParentNodeNotFound` for an unknown parent (the lookup finds nothing),
`Forbidden` for a locked conversation, `{ post, node }` on success. Without
the lookup, `Conversing.reply`'s generated code would be `ParentNotFound`,
named after its `parent` part, close to but not Commons' code.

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
request getPost(post) at "/posts/get"
  check intact(item: post) otherwise NotFound
  found = thePost(post) otherwise NotFound
  answer (post: found)

view thePost(post) : optional (author, content, createdAt, editedAt, rendered)
  p = Posting.getPost(post)
  include author, content, createdAt, editedAt from p
  rendered = Formatting.getRendered(target: post)
```

**Notes**: The original's paired views `readable` and `notReadable` are gone:
each `otherwise` says what the missing case answers. A post that was never
edited keeps its row: `include` never leaves a case out, so its `editedAt`
is simply `null`. **Answers as the original:** `NotFound` for a trashed post
and for a missing one (it is not trashed, so it passes the first line, and
then `thePost` finds nothing), `{ post: {...} }` otherwise. **Exception:** a
post with no rendered text answers `NotFound`; see the Requests
introduction.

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
request acceptInvitation(invitation, temporaryPassword, username, password,
                         displayName) at "/auth/accept-invitation"
  email = Inviting.verify(invitation, credential: temporaryPassword, channel: "email").address
    on InvitationNotFound: fail InvitationInvalid
  user = Authenticating.register(username, password, email)
  Profiling.createProfile(user, displayName, email)
  Inviting.claim(invitation, credential: temporaryPassword, user)
  answer (user)
```

**Notes**: No `check` lines: every failure is a refusal of the action that
meets it. **Answers as the original.** An unknown invitation would draw the
generated `InvitationNotFound` (named after the `invitation` part); the
handler, which binds to `verify` even though the call sits inside an
expression, answers it as `InvitationInvalid`, the code `verify` gives for a
wrong credential, a claimed invitation, or another channel. So a caller
cannot tell an unknown invitation from a bad credential, as Inviting
intends. `UsernameTaken`, the other `register` refusals, and
`ProfileAlreadyExists` are let through. If `createProfile` or `claim`
refused, the original kept the new account, while v10 rolls it back.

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
request dropSeat(session, seat) at "/roster/drop"
  user = activeUser(session) otherwise Unauthorized
  Roling.requireCapability(user, context: Hosting.forum(), capability: "roster:manage")
  Rostering.dropSeat(seat)
  answer (seat)
```

**Notes**: Line for line with the original. **Answers as the original:**
`Forbidden` from `requireCapability` first; then, for an unknown seat,
`dropSeat`'s generated `SeatNotFound` (named after its `seat` part), answered
after the permission check above it; `SeatNotActive` for a seat that is not
active.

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
request registerInitialAdmin(setupSecret, username, password, displayName,
                             email) at "/setup/register-admin"
  check setupSecretMatches(secret: setupSecret) otherwise Unauthorized
  check Authenticating.getUserCount() is 0 otherwise Conflict
  user = Authenticating.register(username, password, email)
  Profiling.createProfile(user, displayName, email)
  answer (user)
```

**Notes**: Three branches built from hand-made opposites
(`is.among(valid, [true])` against `[false]`) become two checks. **Answers as
the original:** `Unauthorized` for a wrong secret, `Conflict` once an account
exists, `register`'s refusals let through. The administrator role comes from
R3, which reacts to `register`.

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
request deletePost(session, post) at "/posts/delete"
  user = activeUser(session) otherwise Unauthorized
  existing = Posting.getPost(post) otherwise PostNotFound
  check intact(item: post) otherwise NotFound
  check existing.author is user otherwise Forbidden
  node = Conversing.getNodeByItem(item: post) otherwise NotFound
  check not Conversing.hasChildren(node) otherwise PostHasReplies
  Posting.delete(post)
  answer (post)
```

**Notes**: 46 lines become 9. The original's five branches repeated the same
reads; here each condition is one line, in the original's order. The
`existing` line stays because the author test needs the post's row.
**Answers as the original:** `PostNotFound`, then `NotFound` for a trashed
post, `Forbidden` for another author's, `PostHasReplies`, and `{ post }`.
**Exception:** a post with no conversation node answers `NotFound`; see the
Requests introduction. R9 does the cleanup.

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
request latestSubmission(session, assignment, submitter) at "/submissions/latest"
  user = activeUser(session) otherwise Unauthorized
  check Rostering.isActiveStudent(user: submitter) otherwise NotFound
  check user is submitter or mayViewAllSubmissions(user) otherwise NotFound
  latest = Submitting.getLatest(assignment, submitter) otherwise none
  answer (submission: latest)

view mayViewAllSubmissions(user)
  Roling.hasCapability(user, context: Hosting.forum(), capability: "submissions:view-all")
```

**Notes**: Six branches become five lines; "self or staff" is one `or`. The
request is named `latestSubmission` because `latest` is a variable in the
same namespace. **Answers as the original:** `NotFound` for an inactive or
unknown submitter, `NotFound` for someone else's submission without the
capability, and `{ submission: null }` for a missing submission or an unknown
assignment (Submitting takes the assignment as a parameter, so an unknown one
simply finds nothing). The original's two `NOT_FOUND` branches could both
match; here the first failing check answers once.

---

## Views

A view's body lists facts, like a reaction's `where` section, without the
keyword.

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
view activeUser(session) : optional (user)
  user = Sessioning.getUser(session)
```

**Notes**: An unknown, ended, or expired token gives no row; each caller says
what that means (`otherwise Unauthorized` in a request; in a reaction's
`where`, the case is left out).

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
view mayModerate(user)
  Roling.hasCapability(user, context: Hosting.forum(), capability: "moderate")
    or not Roling.hasCapabilityHolder(context: Hosting.forum(), capability: "administer")
```

**Notes**: A condition view: its body is the condition. The original's two
alternative `where` blocks become one `or`. `mayNotModerate` is gone: callers
write `check mayModerate(user) otherwise Forbidden`. Commons has 17 such
negated twins, used 142 times. Both queries always answer, so `not` is safe.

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
view otherUsersMentionedIn(post) : many (user)
  author = Posting.getPost(post).author
  each handle in Posting.getMentions(post)
  user = Authenticating.getByUsername(username: handle)
  user is not author
```

**Notes**: A handle with no account leaves its row out, and a missing post
leaves every row out, as in the original. Both sides of `is not` are named,
so neither can be missing.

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
view theGradebook() : (items, learners)
  items = Itemizing.getItems()
  learners : many (learner, rosterName, email, section, cells)
    each s in Rostering.getActiveStudents()
    order by s.rosterName
    learner = s.user
    include rosterName, email, section from s
    cells : many (item, grade, score, status)
      each i in items
      item = i.item
      include grade, score, status from Grading.getGrade(learner, item)
```

**Notes**: The same response, field for field, with no variable list up
front. `whether(...)` disappears: `include` from a call that finds no grade
gives `null` for `grade`, `score`, and `status` and keeps the cell. Nested
lists are declared like small views, and the cells reuse the view's own
`items`. `items` answers rows named by the query's columns (`item`,
`label`, `maxPoints`).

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
view theHomeFeedByActivity() : many (conversation, root, item, createdAt, category, tags,
                                     locked, resolved, post, replyCount, lastActivityAt,
                                     participants)
  each c in Conversing.getConversationsByLastActivity()
  intact(c.item)
  include conversation, root, item, createdAt from c
  post = thePostSummaryOf(item)
  category = Categorizing.getHome(item) otherwise none
  tags = Tagging.getTags(target: item)
  locked = Locking.isLocked(target: conversation)
  resolved = Resolving.isResolved(question: item)
  include replyCount, lastActivityAt, participants from theThreadStatsOf(conversation)

view thePostSummaryOf(item) : optional (author, content, createdAt, editedAt)
  p = Posting.getPost(post: item)
  include author, content, createdAt, editedAt from p

view publicThreadPosts(conversation) : many (node, item, author, createdAt)
  each t in Conversing.getThread(conversation)
  intact(t.item)
  include node, item from t
  p = Posting.getPost(post: item)
  include author, createdAt from p

view theThreadStatsOf(conversation) : (replyCount, lastActivityAt, participants)
  posts = publicThreadPosts(conversation)
  replyCount = count(for each p in posts where exists Conversing.parentOf(node: p.node))
  lastActivityAt = max(for each p in posts select p.createdAt) otherwise none
  participants = distinct(for each p in posts select p.author)
```

**Notes**: The richest response in Commons, and every piece has a form:
filtered rows (`intact`), an optional field (`category`), a nested list
(`tags`), another view as a field (`post`), a spliced view
(`include ... from theThreadStatsOf`), a filtered count, the newest value
(`max`), and distinct values. A conversation whose root post is gone is left
out: `post = thePostSummaryOf(item)` names something that must exist, as
Commons' design says. `thePostSummaryOf` stays a named view because Commons
reuses it in other formers. v10's nested one-row field (`post : (author,
...)`) could replace it here, but whether a nested row that finds nothing
leaves the outer case out is not said (see the last section). The two
`p = Posting.getPost(...)` lines keep their `=` on purpose: `include` alone
never leaves a case out, and a thread post whose record is gone must be left
out. Rows keep the query's activity order.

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
view theTaskList(list, at) : optional (list, title, members, present, openTasks)
  detail = TaskLists.getCategoryDetail(category: list)
  title = detail.description
  members : many (user, displayName)
    each p in Profiling.getProfilesOf(users: taskListMembers(key: detail.name))
    include user, displayName from p
  present : many (user)
    each user in TaskListMembership.getHoldersOfRoleNamed(context: list,
                                                          name: taskListMemberRole)
  openTasks = count(for each t in TaskLists.getItems(category: list)
                    where Tasking.getTask(task: t, at).state is Open)
```

**Notes**: The same response shape; `present` answers `[{ "user": … }]` as
before. A missing task makes `is Open` false, so it is not counted. A stale
`list` gives no row, as the original's `.optional()` did.

---

## Remaining gaps, ambiguities, and changes from v9

Every Commons construct in these examples has a form in v10, and every
request answers as the original for every input a client sends, apart from
the two cases where the original had no defined answer. What remains is
small, and is listed here so that nothing is hidden.

### Gaps: things v10 expresses badly or leaves to the author

1. **Generated codes follow the part's name, which is not always Commons'
   code** (Q4). Passed straight to `Conversing.reply`, an unknown parent would
   answer `ParentNotFound`, not Commons' `ParentNodeNotFound`. Q4 keeps the
   original code because it looks the parent up anyway (it needs the
   conversation for the lock check). Elsewhere, a request that must keep an
   exact legacy code writes a lookup with `otherwise`, or a handler
   (`on ParentNotFound: fail ParentNodeNotFound`).
2. **Ending an expired session at once costs three lines per request**
   (R12). There is no form shared by many requests; the intended answer is a
   timer.
3. **The forum's identity is spelled out at ten call sites**
   (`Hosting.forum()` in R3, R14, R15, Q7, Q10, V2). The draft's
   alternative, a view such as `theForum()`, is no shorter, and constants
   hold only literals.
4. **Named `include`s repeat the header** (`thePost` in Q5,
   `thePostSummaryOf` in F2): the fields are listed in the header and again
   before `from`.
5. **One false alarm** (R3): the warning about a `where` section whose facts
   a sibling may change cannot see that the two siblings never both apply. It
   is a hint in the flow tree, not an error.
6. **Classification values on `String` fields** (R13 audience, R14 and R15
   seat kind, R16 and F3 task state) assume Assigning, Rostering, and Tasking
   declare those classifications; Commons declares them as `String` today.
   This is a concept change, not a language one.
7. **Hosting covers forum-wide checks, not Commons' whole roles API.** The
   examples here pass the forum's identity. Commons' public role endpoints
   accept arbitrary context keys and unresolved user names (the access
   sweep, section 2.5), which a closed `Hosting.Forum or
   Conversing.Conversation` context cannot carry. That is a concept decision
   outside these 32 examples.

### Ambiguities: rules I had to read one way

- **A nested one-row field that finds nothing.** Section 7 allows
  `post : (author, content, createdAt)` with its own body, and a total view's
  nested fields may use lookups. It does not say what happens when the nested
  body finds no row: is the field `null`, is the outer case left out, or is
  it a fault? F2 needs "left out" (a feed row whose root post is gone is
  dropped), so I kept `post = thePostSummaryOf(item)`, whose meaning is
  settled. *Suggestion:* a nested `: (fields)` field must be total like a
  `: (fields)` view, and `: optional (fields)` gives `null`; a naming line in
  the outer body is the way to leave the case out.
- **`x is none`.** A missing value "is nothing, not even another missing
  value", so `x is none` is always false, and `x is not none` is rejected as
  a maybe-missing `is not`. A reader will write both. *Suggestion:* reject
  `is none` and `is not none` with a message pointing to `no x` and
  `exists x`.
- **Several facts on one `where` line.** The draft's `ArchiveUpheldPosts`
  writes `where target = ... and target is a Posting.Post`, a naming fact and
  a condition joined by `and`. I read that `and` may join any facts on one
  line, and that the naming still leaves the case out when nothing is found.
  I wrote one fact per line everywhere.
- **`at` as a name.** `at "/path"` is part of a request header, while many
  triggers bind a part named `at` (R4, R5, R6, R13), and F3's view takes an
  input named `at`. The draft's list of words that are words only where they
  act does not mention `at`. I read it as a word only in a request header,
  after the inputs.
- **`where` has two jobs.** It is a reaction's section and also the guard on
  `if name = ... where`, `for each ... where`, and inside a list. They mean
  the same thing (keep the cases where it holds), so I read no conflict; but
  `if node = ... where not Conversing.hasChildren(node)` inside a `then`
  section is the one place a reader meets `where` inside an action list.

### Where v10 reads worse than v9

- **A `where` section of several facts costs a line.** A lone `where` heads
  the block, so R3, R5, R13, R15, and R16 are one line longer, while R4 and
  R14 break even. The reward is that every reaction has the same three
  sections in the same order, and a reader finds "does it apply?" in one
  place.
- **Bare condition lines in view bodies.** `intact(c.item)`,
  `user is not author`, and `no Conversing.parentOf(node)` stand alone among
  naming lines. In v9 each began with `where`, which marked it as a filter.
  A line such as `intact(c.item)` can look like a call made for its effect
  until the reader learns that views never act. `is not` helps where it
  appears; a bare call does not.
- **R6 is one line longer.** The rendered text and HTML moved from the
  head into `then`, since they do not decide whether the reaction applies.
  That is v10's rule, and it reads more honestly, but it costs the `then`
  block line.
- Elsewhere v10 reads the same or better. `is` and `is not` read as English
  (`t.assignee is user and t.state is Open`). `if node = ...` drops `let`.
  F1 includes the grade straight from the call. R4 nests `getItem` inside the
  `where` section. Q10's capability check fits on one line. The generated
  codes now say which part was missing.

### Line counts

Lines inside code blocks, continuation lines included. Before is the quoted
TypeScript, helpers included; After leaves out blank lines and `--`
comments.

| Group | Before | v9 | v10 |
| --- | ---: | ---: | ---: |
| Reactions R1–R16 | 240 | 125 | 131 |
| Requests Q1–Q10 | 233 | 68 | 67 |
| Views V1–V3 | 29 | 10 | 10 |
| Formers F1–F3 | 130 | 49 | 48 |
| **The 32 examples** | **632** | **252** | **256** |
| Shared declarations (constants, computations, `intact`, Hosting, application lines, startup) | — | 40 | 40 |

R3 and R7 each also replace a twin reaction that the Before column does not
count (about 25 more lines of TypeScript). R12's After is an example request
(7 lines) that shows the optional expired-session branch.
