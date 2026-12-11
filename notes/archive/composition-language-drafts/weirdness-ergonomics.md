# Weirdness check of v11: ergonomics on real code

A fresh reviewer's report. I wrote 19 commons compositions in v11, none of them
among the 32 worked examples. I picked them for being odd, hard, or long. For
each one I judged how it reads and what it was like to write. Part 1 has the
code. Part 2 is the ranked list. Part 3 gives the five changes I would make
first and my overall view.

Commons paths are under `~/Dev/commons/src/compositions/`. Query names drop
the leading `_`, as in the examples file. Error codes are UpperCamel.

## Shared declarations assumed below

```text
view isReadable(post)                       -- commons `readable`, posts.ts
  exists Posting.getPost(post)
  isIntact(item: post)

view isActiveCourseMember(user)
  Rostering.getSeatByUser(user).status is Active

view mayManageRoster(user)
  Roling.hasCapability(user, context: Hosting.forum(), capability: "roster:manage")
-- mayManageGrades, mayViewAllGrades, mayManageAssignments, mayManageLateDays,
-- mayViewAllSubmissions: the same line with their capability. mayAdminister
-- also has the "no administrator yet" alternative, as in V2.

view belongsToList(user, list)
  TaskListMembership.hasCapability(user, context: list, capability: "tasks:manage")
```

---

## Part 1. The compositions in v11

### C1. GetProfile: two answer shapes

`forum/profiles.ts`, lines 46–80, abridged; the formers are in
`forum/fragments.ts`, lines 8–27:

```ts
where(activeUser({ session }).is({ user }), theProfileOf({ user }))
  .then(respond({ profile: thePrivateProfileOf({ user }) })).named("success"),
where(activeUser({ session }).is({ user: reader }).is.not({ user }),
      mayManageRoster({ user: reader }), theProfileOf({ user }))
  .then(respond({ profile: thePrivateProfileOf({ user }) })).named("staff"),
where(activeUser({ session }).is({ user: reader }).is.not({ user }),
      isActiveCourseMember({ user: reader }), mayNotManageRoster({ user: reader }),
      theProfileOf({ user }))
  .then(respond({ profile: theProfileFaceOf({ user }) })).named("member"),
where(activeUser({ session }), no(theProfileOf({ user })))
  .then(respond({ error: "NOT_FOUND" })).named("missing"),
where(activeUser({ session }).is({ user: reader }),
      no(isActiveCourseMember({ user: reader })), mayNotManageRoster({ user: reader }))
  .then(respond({ error: "NOT_FOUND" })).named("hidden"),
```

v11, as I first wrote it (rejected: two answer types):

```text
request getProfile(session, user) at "/profiles/get"
  reader = activeUser(session) otherwise Unauthorized
  fields = Profiling.getProfileFields(user) otherwise NotFound
  if reader is user or mayManageRoster(user: reader)
    answer (profile: fields)
  check isActiveCourseMember(user: reader) otherwise NotFound
  answer (profile: theProfileFaceOf(user))

view theProfileFaceOf(user) : optional (displayName, bio, avatar)
  include displayName, bio, avatar from Profiling.getProfileFields(user)
```

v11, as it has to be:

```text
  ...
  answer (profile: theProfileShownToMembers(user))

view theProfileShownToMembers(user) : optional (displayName, bio, avatar, email)
  include displayName, bio, avatar from Profiling.getProfileFields(user)
  email = none                                  -- what type is this field?
```

**Reads:** the request is good. Five branches become six lines, and
"yourself or staff see the private profile" is one `if`. **Writing:** the
natural code is rejected, because "all answers of one request have one type".
The fix is a view whose only job is to answer a `null`. Then `email = none`
has no type the build can find, since view headers name fields without types.
It is also unclear whether `fields` (a row) and an `optional` view's row
(row or null) count as one type.

### C2. theUserPage

`forum/profiles.ts`, lines 24–44:

```ts
form({
  profile: whether(theProfileFaceOf({ user })),
  roles: each(Roling._getRoles({ user, context: FORUM }).is({ role }))
    .where(Roling._getRoleDetail({ role }).is({ name }))
    .form({ role, name }),
  posts: each(Posting._getByAuthor({ author: user }).is({ post }))
    .where(
      intact({ item: post }),
      whether(Conversing._getNodeByItem({ item: post }).is({ node })),
      whether(Conversing._getConversation({ node }).is({ conversation })),
    )
    .form({ item: post, conversation, post: whether(thePostSummaryOf({ item: post })) }),
}),
```

v11:

```text
view theUserPage(user) : (profile, roles, posts)
  profile = theProfileFaceOf(user) otherwise none
  roles : many (role, name)
    each role in Roling.getRoles(user, context: Hosting.forum())
    name = Roling.getRoleDetail(role).name
  posts : many (item, conversation, post)
    each item in Posting.getByAuthor(author: user)
    isIntact(item)
    node = Conversing.getNodeByItem(item) otherwise none
    conversation = Conversing.getConversation(node) otherwise none
    post = thePostSummaryOf(item) otherwise none
```

**Reads:** very well. The nested fields look like small views, and the
missing-argument rule makes the `node` → `conversation` chain work.
**Writing:** there are four lookups. One must drop the case (`name`) and
three must keep it. The only difference is two words at the end of the line.
I first left `otherwise none` off `post`, and nothing flagged it: every post
without a summary would have vanished from the page.

### C3. theModerationQueue

`forum/moderation.ts`, lines 47–93, abridged (the variable list on lines
49–66 is left out):

```ts
each(Flagging._getOpenTargets({}).is({ target, count }))
  .where(
    Posting._getPost({ post: target }).is({ author, content, createdAt, editedAt }),
    Formatting._getRendered({ target }).is({ rendered }),
    whether(Conversing._getNodeByItem({ item: target }).is({ node })),
    whether(Conversing._getConversation({ node }).is({ conversation })),
  )
  .form({
    target, count, conversation,
    post: form({ author, content, createdAt, editedAt }),
    rendered,
    flags: each(Flagging._getFlags({ target }).is({ flag, reporter, reason, status,
                                                    createdAt: flaggedAt }))
      .where(Flagging._getFlags({ target }).is({ flag, status: "open" }))
      .form({ flag, reporter, reason, createdAt: flaggedAt }),
  }),
```

v11:

```text
view theModerationQueue() : many (target, count, conversation, post, rendered, flags)
  each o in Flagging.getOpenTargets()
  include target, count from o
  p = Posting.getPost(post: target)
  rendered = Formatting.getRendered(target)
  node = Conversing.getNodeByItem(item: target) otherwise none
  conversation = Conversing.getConversation(node) otherwise none
  post : (author, content, createdAt, editedAt)
    include author, content, createdAt, editedAt from p
  flags : many (flag, reporter, reason, createdAt)
    each f in Flagging.getFlags(target)
    f.status is "open"
    include flag, reporter, reason, createdAt from f
```

**Reads:** 46 lines become 13, and the original's odd self-join on the flags
becomes `f.status is "open"`. The field `count` is fine under the
contextual-words rule. **Writing:** this is the same drop-or-keep choice as
C2, four times, with nothing on the left of the line to show which way each
goes. The original's `createdAt: flaggedAt` rename is not needed, because
names in a nested field are local. That is good.

### C4. theInboxOf, theNotificationPresentationOf, ReadInbox

`forum/notifications.ts`, lines 199–239, abridged:

```ts
export const theNotificationPresentationOf = former(
  "the notification presentation of (item)",
  ({ item }, { author, content, createdAt, editedAt, username, displayName, avatar }) =>
    where(
      Posting._getPost({ post: item }).is({ author, content, createdAt, editedAt }),
      Authenticating._getById({ user: author }).is({ username }),
      whether(Profiling._getProfileFields({ user: author }).is({ displayName, avatar })),
    ).form({
      post: form({ author, content, createdAt, editedAt }),
      actor: form({ user: author, username, displayName, avatar }),
    }),
);
export const theInboxOf = former("the inbox of (user)",
  ({ user }, { notification, kind, link, createdAt, read }) =>
    each(Notifying._getInbox({ recipient: user }).is({ notification, kind, link, createdAt, read }))
      .form({ notification, kind, link, createdAt, read })
      .splicing(whether(theNotificationPresentationOf({ item: link }))),
);
export const ReadInbox = endpoint("/notifications/inbox", ({ session, user }) =>
  receive({ session })
    .where(activeUser({ session }).is({ user }))
    .then(respond({ notifications: theInboxOf({ user }) })),
);
```

v11:

```text
view theInboxOf(user) : many (notification, kind, link, createdAt, read, post, actor)
  each n in Notifying.getInbox(recipient: user)
  include notification, kind, link, createdAt, read from n
  include post, actor from theNotificationPresentationOf(item: link) otherwise none

view theNotificationPresentationOf(item) : optional (post, actor)
  p = Posting.getPost(post: item)
  account = Authenticating.getById(user: p.author)
  face = Profiling.getProfileFields(user: p.author) otherwise none
  post : (author, content, createdAt, editedAt)
    include author, content, createdAt, editedAt from p
  actor : (user, username, displayName, avatar)
    user = p.author
    username = account.username
    include displayName, avatar from face

request readInbox(session) at "/notifications/inbox"
  user = activeUser(session) otherwise Unauthorized
  answer (notifications: theInboxOf(user))
```

**Reads:** it is clear once you know the rules. The optional `link` column
makes `include` give a missing `link`. The missing argument then skips the
call to a required part, and `otherwise none` keeps the row. **Writing:**
three separate rules work together to give "keep the row, null the post",
and getting any one wrong silently drops inbox rows. `p.author` needs
`user:` twice because the part is named `user`.

### C5. MarkRead and Dismiss

`forum/notifications.ts`, lines 250–259 (Dismiss, lines 268–277, is the
same with `dismiss`):

```ts
export const MarkRead = endpoint(
  "/notifications/markRead",
  ({ session, notification, user, marked }) =>
    receive({ session, notification })
      .where(activeUser({ session }).is({ user }))
      .then(
        Notifying.markRead({ notification, recipient: user }).responds({ notification: marked }),
      )
      .then(respond({ notification: marked })),
);
```

v11:

```text
request markRead(session, notification) at "/notifications/markRead"
  user = activeUser(session) otherwise Unauthorized
  Notifying.markRead(notification, recipient: user)
  answer (notification)

request dismiss(session, notification) at "/notifications/dismiss"
  user = activeUser(session) otherwise Unauthorized
  Notifying.dismiss(notification, recipient: user)
  answer (notification)
```

**Reads:** perfect. **What is not visible:** `NotificationNotFound` has two
sources: the generated code for an unknown notification, and Notifying's
deliberate refusal for someone else's notification (Notifying.md, line 42).
The concept author has to spell the generated name exactly, and that name
comes from the *part* name `notification`. Rename the part, and clients
start seeing two codes.

### C6. AcceptAnswer, theResolutionOf, GetResolution (the names `answer`)

`forum/resolutions.ts`, lines 11–21, 36–65, and 91–100, abridged:

```ts
export const theResolutionOf = former("the resolution of (question)",
  ({ question }, { answer, resolvedBy, resolvedAt }) =>
    each(Resolving._getResolution({ question }).is({ answer, resolvedBy, resolvedAt }))
      .where(readable({ post: answer }))
      .form({ answer, resolvedBy, resolvedAt }),
);
export const AcceptAnswer = endpoint("/resolutions/accept",
  ({ session, question, answer, user, at, resolution }) =>
    receive({ session, question, answer }).then(
      where(now(at), activeUser({ session }).is({ user }), authored({ user, post: question }),
            readable({ post: question }), readable({ post: answer }))
        .then(Resolving.accept({ question, answer, by: user, at }).responds({ resolution }))
        .then(respond({ resolution })).named("accepted"),
      where(activeUser({ session }).is({ user }), didNotAuthor({ user, post: question }),
            readable({ post: question }), readable({ post: answer }))
        .then(respond({ error: "FORBIDDEN" })).named("not-author"),
      where(activeUser({ session }), notReadable({ post: question }))
        .then(respond({ error: "NOT_FOUND" })).named("hidden-question"),
      where(activeUser({ session }), readable({ post: question }), notReadable({ post: answer }))
        .then(respond({ error: "NOT_FOUND" })).named("hidden-answer"),
    ),
);
```

v11:

```text
request acceptAnswer(session, question, answer) at "/resolutions/accept"
  user = activeUser(session) otherwise Unauthorized
  check isReadable(post: question) otherwise NotFound
  check isReadable(post: answer) otherwise NotFound
  check Posting.getPost(post: question).author is user otherwise Forbidden
  resolution = Resolving.accept(question, answer, by: user, at: now)
  answer (resolution)

view theResolutionOf(question) : many (answer, resolvedBy, resolvedAt)
  r = Resolving.getResolution(question)
  isReadable(post: r.answer)
  include answer, resolvedBy, resolvedAt from r

request getResolution(question) at "/resolutions/get"
  check isReadable(post: question) otherwise NotFound
  answer (resolution: theResolutionOf(question))
```

**Reads:** four branches become five lines, in the original's order.
`answer (resolution)` appears two lines after `answer` is used as a value. It
is unambiguous, because a step word counts only at the start of a step, and
the eye gets used to it. **Writing:** no trouble. `isReadable(post: …)` takes
a label three times, though the view has only one part.

### C7. Me

`access/auth.ts`, lines 122–130:

```ts
export const Me = endpoint("/auth/me", ({ session, user, username, email, profile }) =>
  receive({ session })
    .where(
      activeUser({ session }).is({ user }),
      Authenticating._getById({ user }).is({ username, email }),
      Profiling._getProfile({ user }).is({ profile }),
    )
    .then(respond({ user, username, email, profile })),
);
```

v11:

```text
request me(session) at "/auth/me"
  user = activeUser(session) otherwise Unauthorized
  account = Authenticating.getById(user) otherwise UserNotFound
  profile = Profiling.getProfile(user) otherwise ProfileNotFound
  answer (user, username: account.username, email: account.email, profile)
```

**Reads:** fine. The two new codes replace the original's timeout (access
sweep, section 2.4). **Writing:** the original named `username, email` once.
In v11 I must name a row (`account`) and then write each field twice in the
answer. `(username, email) = Authenticating.getById(user) otherwise …` looks
natural, but v11 shows taking a row apart only for action outputs.

### C8. RoleGet, DefineRole, GrantRole

`access/roles.ts`, lines 27–56 and 89–93, abridged:

```ts
export const DefineRole = endpoint("/roles/define", ({ session, name, capabilities, user, role }) =>
  receive({ session, name, capabilities }).then(
    where(activeUser({ session }).is({ user }), mayAdminister({ user }))
      .then(Roling.defineRole({ name, capabilities }).responds({ role }))
      .then(respond({ role })).named("success"),
    where(activeUser({ session }).is({ user }), mayNotAdminister({ user }))
      .then(respond({ error: "FORBIDDEN" })).named("forbidden"),
  ),
);
export const GrantRole = endpoint("/roles/grant",
  ({ session, user, context, role, actor, subject, resolved, grant }) => ...
      where(activeUser({ session }).is({ user: actor }), mayAdminister({ user: actor }),
            Authenticating._denotedUser({ ref: user }).is({ user: subject }),
            Roling._denotedRole({ ref: role }).is({ role: resolved }))
        .then(Roling.grant({ user: subject, context, role: resolved }).responds({ grant }))
        ...
export const RoleGet = endpoint("/roles/get", ({ role, name, capabilities }) =>
  receive({ role })
    .where(Roling._getRoleDetail({ role }).is({ name, capabilities }))
    .then(respond({ name, capabilities })),
);
```

v11 (GrantRole uses the access sweep's value-typed keys, section 2.5):

```text
request defineRole(session, name, capabilities) at "/roles/define"
  user = activeUser(session) otherwise Unauthorized
  check mayAdminister(user) otherwise Forbidden
  role = Roling.defineRole(name, capabilities)
  answer (role)

request roleGet(role) at "/roles/get"
  detail = Roling.getRoleDetail(role) otherwise RoleNotFound
  answer (name: detail.name, capabilities: detail.capabilities)

request grantRole(session, user: UserKey, context: ContextKey, role: RoleRef) at "/roles/grant"
  actor = activeUser(session) otherwise Unauthorized
  check mayAdminister(user: actor) otherwise Forbidden
  subject = Authenticating.denotedUser(ref: user)
  resolved = Roling.denotedRole(ref: role)
  grant = Roling.grant(user: subject, context, role: resolved)
  answer (grant)
```

**Reads:** `defineRole` is ideal. In `grantRole`, the word `user` is the
wire input, a type annotation's left side (`user: UserKey`), and a part label
(`user: actor`, `user: subject`). All of them sit within four lines, and none
of them is the signed-in user. **Writing:** `roleGet` wants
`answer Roling.getRoleDetail(role)`, but v11 does not say what an `answer`
of an optional query gives when nothing is found. So I named the row and
wrote each field twice.

### C9. ImportSeats and LinkUser

`course/roster.ts`, lines 206–245, abridged:

```ts
export const ImportSeats = endpoint("/roster/import", ({ session, rows, user, created, skipped }) =>
  receive({ session, rows }).then(
    where(activeUser({ session }).is({ user }), mayManageRoster({ user }))
      .then(Rostering.importSeats({ rows }).responds({ created, skipped }))
      .then(respond({ created, skipped })).named("success"),
    ...
export const LinkUser = endpoint("/roster/link-user",
  ({ session, seat, user: target, actor, linked }) =>
    receive({ session, seat, user: target }).then(
      where(activeUser({ session }).is({ user: actor }), mayManageRoster({ user: actor }))
        .then(Rostering.claimSeat({ seat, user: target }).responds({ seat: linked }))
        .then(respond({ seat: linked })).named("success"),
      ...
```

v11:

```text
request importSeats(session, rows) at "/roster/import"
  user = activeUser(session) otherwise Unauthorized
  check mayManageRoster(user) otherwise Forbidden
  (created, skipped) = Rostering.importSeats(rows)
  answer (created, skipped)

request linkUser(session, seat, user) at "/roster/link-user"
  actor = activeUser(session) otherwise Unauthorized
  check mayManageRoster(user: actor) otherwise Forbidden
  linked = Rostering.claimSeat(seat, user).seat
  answer (seat: linked)
```

**Reads:** `importSeats` is ideal. (Losing a prefix of imported seats after a
failure is the decided transaction rule.) **Writing `linkUser`:** I made two
mistakes.

- First I wrote `linked = Rostering.claimSeat(seat, user)`. `claimSeat`
  returns `(seat, kind, user, section)` (Rostering.md, line 96), because
  reactions need those columns, so `linked` was a row and
  `answer (seat: linked)` answered a nested object. Nothing rejected it.
- The original renames the wire input `user` to `target`. v11 cannot rename
  an input, so `user` here is the *target*. Out of habit from about a hundred
  other requests, I typed `check mayManageRoster(user)`. That compiles, and it
  checks the target's permission instead of the caller's. StudentsDetail
  (`course/notes.ts`, lines 217–243) has the same shape.

### C10. GradesItem, GradesScoreCriterion, GradesReleaseItem

`course/grades.ts`, lines 153–183, 291–330, and 346–358, abridged:

```ts
where(activeUser({ session }).is({ user }), mayViewAllGrades({ user }),
      Itemizing._getItem({ item }).is({ label, maxPoints, status }))
  .then(respond({ item, label, maxPoints, status, criteria: theCriteriaOf({ item }) }))
...
where(activeUser({ session }).is({ user }), mayManageGrades({ user }),
      Itemizing._getCriterion({ criterion }).is({ item, maxPoints: critMax }))
  .then(Grading.scoreCriterion({ learner, item, criterion, points, outOf: critMax, feedback })
    .responds({ criterionScore }))
...
where(activeUser({ session }).is({ user }), mayManageGrades({ user }),
      Itemizing._getCriterion({ criterion }).is.not({ item }))
  .then(respond({ error: "CRITERION_NOT_FOUND" })).named("cross-item"),
...
.then(Grading.releaseItem({ item, at }).responds({ released }))
.then(respond({ released }))
```

v11:

```text
request gradesItem(session, item) at "/grades/item"
  user = activeUser(session) otherwise Unauthorized
  check mayViewAllGrades(user) otherwise Forbidden
  detail = Itemizing.getItem(item) otherwise GradeItemNotFound
  answer (item, label: detail.label, maxPoints: detail.maxPoints, status: detail.status,
          criteria: Itemizing.getCriteria(item))

request gradesScoreCriterion(session, learner, item, criterion, points, feedback)
    at "/grades/score-criterion"                -- not allowed: see item 15
  user = activeUser(session) otherwise Unauthorized
  check mayManageGrades(user) otherwise Forbidden
  c = Itemizing.getCriterion(criterion) otherwise CriterionNotFound
  check c.item is item otherwise CriterionNotFound
  criterionScore = Grading.scoreCriterion(learner, item, criterion, points,
                                          outOf: c.maxPoints, feedback)
  answer (criterionScore)

request gradesReleaseItem(session, item) at "/grades/release-item"
  user = activeUser(session) otherwise Unauthorized
  check mayManageGrades(user) otherwise Forbidden
  released = Grading.releaseItem(item, at: now)
  answer (released)
```

**Reads:** `gradesScoreCriterion` is the best case for v11. The original's
"missing" and "cross-item" branches become two lines that clearly give the
same code. `criteria: Itemizing.getCriteria(item)` answers the query's rows
directly, so the former `theCriteriaOf` disappears. **Writing:**
`gradesItem` has the C7 problem: three `detail.` fields written twice. A long
request header cannot put `at` on its own line.

### C11. OpenList and ExtendList, with their computations

`tasks/lists.ts`, lines 106–152, abridged:

```ts
receive({ session, members, title })
  .where(activeUser({ session }), compute(computations.taskListKey, { members }, key))
  .then(TaskListMembership.ensureRole({ name: TASK_LIST_MEMBER_ROLE,
                                        capabilities: TASK_LIST_MEMBER_CAPABILITIES }).responds({ role }))
  .then(TaskLists.ensureCategory({ name: key, description: title }).responds({ category: list }))
  .then(respond({ list })),
{ input: { required: ["session", "members"], defaults: { title: "" } } },
...
where(activeUser({ session }).is({ user }), belongsToList({ user, list }),
      TaskLists._getCategoryDetail({ category: list }).is({ name: held }),
      compute(computations.taskListExtension, { key: held, members }, enlarged))
  .then(TaskLists.renameCategory({ category: list, name: enlarged }).responds({ category: extended }))
  .then(respond({ list: extended })).named("success"),
where(activeUser({ session }).is({ user }), belongsToList({ user, list }),
      no(TaskLists._getCategoryDetail({ category: list })))
  .then(respond({ error: "NOT_FOUND" })).named("missing"),
```

v11:

```text
constant taskListMemberRole = "task-list-member"
constant taskListMemberCapabilities = ["tasks:manage"]
computation taskListKey(members: TaskListMembers) : (key: TaskLists.Name)
computation taskListExtension(key: TaskLists.Name, members: TaskListMembers)
    : (enlarged: TaskLists.Name)

request openList(session, members, title = "") at "/tasklists/open"
  check exists activeUser(session) otherwise Unauthorized
  TaskListMembership.ensureRole(name: taskListMemberRole, capabilities: taskListMemberCapabilities)
  list = TaskLists.ensureCategory(name: taskListKey(members), description: title)
  answer (list)

request extendList(session, list, members) at "/tasklists/extend"
  user = activeUser(session) otherwise Unauthorized
  check belongsToList(user, list) otherwise Forbidden
  held = TaskLists.getCategoryDetail(category: list).name otherwise NotFound
  TaskLists.renameCategory(category: list, name: taskListExtension(key: held, members))
  answer (list)
```

**Reads:** good. A computation is an ordinary call and can be an argument.
**Writing:** two small doubts. Should I write `check exists activeUser(…)` or
`user = …` with `user` unused? v11 allows both, against principle 5. And the
generic part names of a renamed instance (`category: list`, `item: task`)
show up on every call. That is the price of reusing Categorizing, not a
language fault.

### C12. CreateTask

`tasks/tasks.ts`, lines 108–131, abridged:

```ts
where(now(at), activeUser({ session }).is({ user }), belongsToList({ user, list }))
  .then(Tasking.create({ title, details, startsAt, endsAt, assignee: null, at }).responds({ task }))
  .then(TaskLists.assign({ item: task, category: list }))
  .then(respond({ task })).named("success"),
where(activeUser({ session }).is({ user }), doesNotBelongToList({ user, list }))
  .then(respond({ error: "FORBIDDEN" })).named("forbidden"),
{ input: { required: ["session", "list", "title", "startsAt", "endsAt"], defaults: { details: "" } } },
```

v11:

```text
request createTask(session, list, title, details = "", startsAt, endsAt) at "/tasks/create"
  user = activeUser(session) otherwise Unauthorized
  check belongsToList(user, list) otherwise Forbidden
  task = Tasking.create(title, details, startsAt, endsAt, assignee: none, at: now)
  TaskLists.assign(item: task, category: list)
  answer (task)
```

**Reads:** ideal. `assignee: none` says what `null` meant. In a header,
`details = ""` uses `=` for a default, while principle 3 keeps `=` for
naming. Nobody will misread it.

### C13. Revise and Publish (assignments)

`course/assignments.ts`, lines 227–310, abridged (Revise lists its eleven
inputs three times, on lines 229–256, and again in the call on 260–272):

```ts
.then(Assigning.revise({ assignment, title, instructions, kind, availableAt, dueAt, closeAt,
                         acceptsSubmissions, audience, targets, at }).responds({ assignment: revised }))
.then(respond({ assignment: revised }))
...
{ input: { required: [...], defaults: { closeAt: null, targets: [] } } },
...
.then(Assigning.publish({ assignment, at }).responds({ assignment: published }))
.then(respond({ assignment: published }))
```

v11:

```text
request reviseAssignment(session, assignment, title, instructions, kind, availableAt,
                         dueAt, optional closeAt, acceptsSubmissions, audience,
                         targets = []) at "/assignments/revise"
  user = activeUser(session) otherwise Unauthorized
  check mayManageAssignments(user) otherwise Forbidden
  Assigning.revise(assignment, title, instructions, kind, availableAt, dueAt, closeAt,
                   acceptsSubmissions, audience, targets, at: now)
  answer (assignment)

request publishAssignment(session, assignment) at "/assignments/publish"
  user = activeUser(session) otherwise Unauthorized
  check mayManageAssignments(user) otherwise Forbidden
  Assigning.publish(assignment, at: now)
  answer (assignment)
```

**Reads:** passing arguments by bare name makes the eleven-argument call
compact, and `optional closeAt` and `targets = []` replace the `defaults`
object. **Writing:** this is the C9 trap again. My first version mirrored the
original: `revised = Assigning.revise(…)` and `answer (assignment: revised)`.
`revise` returns five columns and `publish` returns four (Assigning.md, lines
79 and 101), because the audience reactions need them. So both answers
silently became objects. The request also has to be renamed, because commons
has two `Revise`, two `Archive`, and two `Resolve`.

### C14. Submit

`course/assignments.ts`, lines 432–449:

```ts
export const Submit = endpoint(
  "/assignments/submit",
  ({ session, assignment, content, user, at, post, submission }) =>
    receive({ session, assignment, content }).then(
      where(now(at), activeUser({ session }).is({ user }), isActiveStudent({ user }))
        .then(Posting.create({ author: user, content, at }).responds({ post }))
        .then(
          Submitting.submit({ assignment, submitter: user, artifact: post, at }).responds({
            submission,
          }),
        )
        .then(respond({ submission }))
        .named("success"),
      where(activeUser({ session }).is({ user }), isNotActiveStudent({ user }))
        .then(respond({ error: "FORBIDDEN" }))
        .named("forbidden"),
    ),
);
```

v11:

```text
request submit(session, assignment, content) at "/assignments/submit"
  user = activeUser(session) otherwise Unauthorized
  check Rostering.isActiveStudent(user) otherwise Forbidden
  post = Posting.create(author: user, content, at: now)
  submission = Submitting.submit(assignment, submitter: user, artifact: post, at: now)
  answer (submission)
```

**Reads:** ideal. Nothing odd. `Posting.create`'s reactions (rendering,
revision) run before the next line, by design, and the flow tree lists them.

### C15. GetAssignment

`course/assignments.ts`, lines 337–367, abridged:

```ts
where(activeUser({ session }).is({ user }), isActiveStudent({ user }),
      Assigning._isAssigned({ assignment, assignee: user }).is({ assigned: true }),
      Assigning._getAssignments({}).is({ assignment, status: "PUBLISHED" }),
      theAssignment({ assignment }).is({ detail }))
  .then(respond({ assignment: detail })).named("found"),
where(activeUser({ session }).is({ user }), isActiveStudent({ user }),
      Assigning._isAssigned({ assignment, assignee: user }).is({ assigned: false }))
  .then(respond({ assignment: null })).named("not-assigned"),
...
```

v11, as I first wrote it:

```text
request getAssignment(session, assignment) at "/assignments/get"
  user = activeUser(session) otherwise Unauthorized
  check Rostering.isActiveStudent(user) otherwise Forbidden
  if Assigning.isAssigned(assignment, assignee: user)
    if detail = Assigning.getDetail(assignment) where detail.status is Published
      answer (assignment: detail)
  answer (assignment: none)
```

**Writing:** this looks right, but it is wrong. `isAssigned` is a `: (…)`
query, and `assignment` is Assigning's own identity. For an unknown
assignment, the `if` line therefore fails the whole request with a generated
`AssignmentNotFound`, while the original answered `{ assignment: null }`.
Nothing on the line shows that exit. The fix is
`if assignment in Assigning.Assignments and Assigning.isAssigned(…)`. Even
then, v11 does not say that `in` narrows the right side of `and`, so the
build may still list `AssignmentNotFound`.

### C16. Attempts and Balance (self-or-staff reads, like Latest)

`course/submissions.ts`, lines 131–156; `course/late-days.ts`, lines 14–22
and 161–187, abridged:

```ts
where(activeUser({ session }).is({ user: submitter }), isActiveStudent({ user: submitter }))
  .then(respond({ attempts: theAttempts({ assignment, submitter }) })).named("attempts"),
where(activeUser({ session }).is({ user }).is.not({ user: submitter }),
      mayViewAllSubmissions({ user }), isActiveStudent({ user: submitter }))
  .then(respond({ attempts: theAttempts({ assignment, submitter }) })).named("staff-attempts"),
where(activeUser({ session }).is({ user }).is.not({ user: submitter }),
      mayNotViewAllSubmissions({ user }))
  .then(respond({ error: "NOT_FOUND" })).named("attempts-hidden"),
where(activeUser({ session }), isNotActiveStudent({ user: submitter }))
  .then(respond({ error: "NOT_FOUND" })).named("attempts-missing"),
...
export const theLateDayBalanceOf = former("the late-day balance of (learner)",
  ({ learner }, { granted, used, remaining }) =>
    where(Banking._getBalance({ learner }).is({ granted, used, remaining }))
      .form({ granted, used, remaining }));
```

v11:

```text
request attempts(session, assignment, submitter) at "/submissions/attempts"
  user = activeUser(session) otherwise Unauthorized
  check Rostering.isActiveStudent(user: submitter) otherwise NotFound
  check user is submitter or mayViewAllSubmissions(user) otherwise NotFound
  answer (attempts: Submitting.getAttempts(assignment, submitter))

request balance(session, learner) at "/late-days/balance"
  user = activeUser(session) otherwise Unauthorized
  check Rostering.isActiveStudent(user: learner) otherwise NotFound
  check user is learner or mayManageLateDays(user) otherwise NotFound
  answer (balance: Banking.getBalance(learner))
```

**Reads:** this is v11 at its best. "Yourself or staff" is one `or`, and
both formers disappear because an answer field takes a query's rows. I count
about 20 commons formers that are plain projections like these and simply
go away.

### C17. theTasksIn

`tasks/tasks.ts`, lines 17–50. The former lists ten names three times:

```ts
each(TaskLists._getItems({ category: list }).is({ item: task }))
  .where(Tasking._getTask({ task, at }).is({ title, details, startsAt, endsAt, assignee,
                                             state, overdue, createdAt, updatedAt }))
  .arranged(endsAt)
  .form({ task, title, details, startsAt, endsAt, assignee, state, overdue, createdAt, updatedAt }),
```

v11:

```text
view theTasksIn(list, at) : many (task, title, details, startsAt, endsAt, assignee, state,
                                  overdue, createdAt, updatedAt)
  each task in TaskLists.getItems(category: list)
  t = Tasking.getTask(task, at)
  include title, details, startsAt, endsAt, assignee, state, overdue, createdAt, updatedAt from t
  order by endsAt
```

**Writing:** the view exists only to add `task` to `getTask`'s row, yet I
still list nine fields twice. The same happens in theTasksAssignedTo,
theStaffNotesOn, theNotesShownTo, and theDashboardSeatOf. The build catches
a mistake in the lists, but typing them is tedious.

### C18. theStaffDashboardCounts

`course/calendar.ts`, lines 75–85:

```ts
form({
  assignments: each(Assigning._getAssignments({}).is({ assignment })).count(),
  gradeItems: each(Itemizing._getItems({}).is({ item })).count(),
  lateDayUses: each(Rostering._getActiveStudents({}).is({ user: learner }))
    .where(Banking._getUses({ learner }).is({ use, status: "APPLIED" }))
    .count(),
}),
```

v11:

```text
view theStaffDashboardCounts() : (assignments, gradeItems, lateDayUses)
  assignments = count(Assigning.getAssignments())
  gradeItems = count(Itemizing.getItems())
  lateDayUses = count(appliedActiveUses())

view appliedActiveUses() : many (use)
  each s in Rostering.getActiveStudents()
  each u in Banking.getUses(learner: s.user)
  u.status is Applied
  use = u.use
```

**Writing:** a list expression takes only one `each`, so counting over a
two-level join needs a helper view, with a field (`use`) that nobody reads.
The alternative,
`sum(each s in … select count(each u in … where u.status is Applied))`, is
worse.

### C19. theDashboardSeatOf (a field named like the input)

`course/calendar.ts`, lines 34–58, abridged:

```ts
"the dashboard seat of (user)",
({ user }, { seat, holder, externalKey, email, rosterName, kind, section, status }) =>
  each(Rostering._getSeatByUser({ user }).is({ seat, user: holder, externalKey, email,
                                               rosterName, kind, section, status }))
    .form({ seat, user: holder, externalKey, email, rosterName, kind, section, status }),
```

v11:

```text
view theDashboardSeatOf(user) : many (seat, user, externalKey, email, rosterName, kind,
                                      section, status)
  s = Rostering.getSeatByUser(user)
  include seat, externalKey, email, rosterName, kind, section, status from s
```

**Writing:** I first included `user` from `s`, and got "user bound twice".
The input `user` fills the field `user` automatically. Here that happens to
be right, because the query returns the same user. A reader of the original
sees `user: holder` (the seat's own user column), while a reader of v11 sees
nothing at all.

---

## Part 2. Ranked list

### 1. In a view, a lookup without `otherwise none` silently drops the row

- **What:** whether a missing lookup removes the row or leaves the field
  `null` depends only on whether the line ends in `otherwise none`, and the
  silent choice (drop) is the default.
- **Where:** C2 (3 lookups keep, 1 drops), C3 (2 keep, 2 drop), C4, and F1's
  gradebook cells and theReleasedGradesOf's `label` in the examples.
- **Why it matters:** forgetting it is a silent data loss in a read that
  looks right. The user page loses posts without a conversation, and the
  inbox loses notifications without a link. Tests with tidy data pass. The
  generated client type does not show the choice either.
- **Fix:** say it in the header, where the API is. `optional` marks a field
  that may be `null`, just as `optional note` marks a request input. A lookup
  that gives an `optional` field keeps the case and leaves the field missing.
  Any other lookup leaves the case out. A field that can be missing (an
  optional column, a `max` of a possibly empty list) must be declared
  `optional`, and the build says so. `otherwise none` stays for steps and for
  intermediate names.

  ```text
  -- before
  view theUserPage(user) : (profile, roles, posts)
    profile = theProfileFaceOf(user) otherwise none
    ...
    posts : many (item, conversation, post)
      each item in Posting.getByAuthor(author: user)
      isIntact(item)
      node = Conversing.getNodeByItem(item) otherwise none
      conversation = Conversing.getConversation(node) otherwise none
      post = thePostSummaryOf(item) otherwise none

  -- after
  view theUserPage(user) : (optional profile, roles, posts)
    profile = theProfileFaceOf(user)
    ...
    posts : many (item, optional conversation, optional post)
      each item in Posting.getByAuthor(author: user)
      isIntact(item)
      conversation = Conversing.getConversation(node: Conversing.getNodeByItem(item))
      post = thePostSummaryOf(item)
  ```

  The header then matches the generated type (`T | null`) field by field.
  The cost is that optional columns such as `editedAt` must be marked in
  every view that answers them.

### 2. An action's extra output columns silently change what the request answers

- **What:** `x = Action(…)` names a value when the action returns one column
  and a row when it returns several. A row is a legal answer field, so
  nothing catches the change.
- **Where:** C9 (`Rostering.claimSeat`, 4 columns), C13
  (`Assigning.revise`, 5 columns; `publish`, 4). ClaimSeat and ReinstateSeat
  have the same shape: at least five commons requests.
- **Why it matters:** actions grow columns for the sake of reactions, which
  is the normal way a concept evolves. The request that mirrors the original
  (`revised = …` / `answer (assignment: revised)`) compiles and answers
  `{ "assignment": { "assignment": …, "status": … } }`. Section 3 of the
  draft says the type checker points to each use. For answers, it does not.
- **Fix:** a several-column action output has no single value. Take it apart
  or pick a column. As a whole, it may not be answered or passed, and a hint
  names the columns. Queries and views keep their row values (answering a
  row is their point).

  ```text
  -- before (accepted today, wrong on the wire)
  linked = Rostering.claimSeat(seat, user)
  answer (seat: linked)

  -- after (the first form is rejected: "claimSeat gives (seat, kind, user, section);
  -- did you mean `.seat`?")
  linked = Rostering.claimSeat(seat, user).seat
  answer (seat: linked)
  ```

### 3. A total query in a condition can end the request with a code nobody wrote

- **What:** `if Assigning.isAssigned(assignment, …)` fails the request with a
  generated `AssignmentNotFound` when the client sends an unknown assignment.
  The exit is invisible on its line.
- **Where:** C15 (the original answered `{ assignment: null }`). The same
  holds for any `: (…)` query over a client identity in `if`, `check`, or
  `and`/`or`.
- **Why it matters:** principle 1 says every exit is on the line that causes
  it, and this one is not visible there. A student reads `if` as "true or
  false". The fix needs `x in Concept.Set`, and v11 does not say that it
  narrows the right side of `and`.
- **Fix:** keep the rule, but make it visible and fixable.
  1. State that `x in Concept.Set` narrows to the right in `and` and `or`,
     like `exists` and `is a`.
  2. The build attaches a hint to each condition line that can answer a
     generated `<Part>NotFound`: "this condition answers AssignmentNotFound
     for an unknown assignment; test `assignment in Assigning.Assignments`
     first if you mean false."

  ```text
  -- before
  if Assigning.isAssigned(assignment, assignee: user)
  -- after
  if assignment in Assigning.Assignments and Assigning.isAssigned(assignment, assignee: user)
  ```

### 4. A request input cannot be renamed, so `user` sometimes means "the other user"

- **What:** when the wire name is `user` but it is the *target*, the
  signed-in user needs another name, and the habitual
  `check mayManageRoster(user)` compiles while checking the wrong person.
- **Where:** C9 LinkUser, StudentsDetail (`course/notes.ts`, lines 217–243),
  and C8 GrantRole and RevokeRole.
- **Why it matters:** this is a permission check that is silently wrong.
  About a hundred requests teach the reader that `user` is the caller.
- **Fix:** a local name for an input in the header. Then the habitual lines
  stay correct.

  ```text
  -- before
  request linkUser(session, seat, user) at "/roster/link-user"
    actor = activeUser(session) otherwise Unauthorized
    check mayManageRoster(user: actor) otherwise Forbidden
    linked = Rostering.claimSeat(seat, user).seat

  -- after
  request linkUser(session, seat, user as target) at "/roster/link-user"
    user = activeUser(session) otherwise Unauthorized
    check mayManageRoster(user) otherwise Forbidden
    linked = Rostering.claimSeat(seat, user: target).seat
  ```

  `as` already gives a concept a second name in the application file. If
  that clash matters, `target from user` would do.

### 5. Answers that differ by one field force an extra view and an untyped `none`

- **What:** a request whose answers differ only by a missing field (`email`
  for non-staff) cannot be written naturally. The workaround is a view that
  answers `email = none`, a field with no type.
- **Where:** C1 GetProfile.
- **Why it matters:** the natural code is rejected, and the workaround adds a
  view whose only job is a `null`. It is also not clear that a view field
  bound only to `none` can be typed at all, or whether `T` and `T | null`
  count as one answer type.
- **Fix (recommended):** answers that differ only by missing fields unify,
  and a field missing from one answer is `null` there. The generated type
  makes those fields nullable. This is the sweep's option (a), done by the
  build instead of by hand.

  ```text
  -- before
    answer (profile: theProfileShownToMembers(user))
  view theProfileShownToMembers(user) : optional (displayName, bio, avatar, email)
    include displayName, bio, avatar from Profiling.getProfileFields(user)
    email = none

  -- after
    answer (profile: theProfileFaceOf(user))
  ```

  Whatever is chosen, also allow a type on a view header's field
  (`email: Profiling.Email`), as views written in code already have. A field
  bound only to `none` needs one.

### 6. Answering a looked-up row's fields means naming it and writing each field twice

- **What:** there is no short way to answer some columns of a lookup. You
  name the row and write `label: detail.label` for each field. Whether
  `answer <optional query>` works, and what it answers when nothing is
  found, is not stated.
- **Where:** C7 Me, C8 RoleGet, C10 GradesItem. Login has the same need with
  action outputs.
- **Why it matters:** the original named each field once. This is tedious,
  and the habit leads authors to answer the whole row (see item 2).
- **Fix:** let a lookup be taken apart like an action's outputs, any subset
  by column name, with the rules of `=` and `otherwise`. Also state what
  `answer <optional query>` does when nothing is found (I suggest it is not
  allowed: use `otherwise`).

  ```text
  -- before
  account = Authenticating.getById(user) otherwise UserNotFound
  ...
  answer (user, username: account.username, email: account.email, profile)

  -- after
  (username, email) = Authenticating.getById(user) otherwise UserNotFound
  ...
  answer (user, username, email, profile)
  ```

### 7. One-part calls still need a label whenever the local name differs

- **What:** `isReadable(post: question)`, `mayManageRoster(user: actor)`,
  `Posting.getPost(post: target)`, `Rostering.isActiveStudent(user: learner)`.
- **Where:** about 22 labels in these 19 compositions, almost all on calls
  with one part.
- **Why it matters:** this is noise on the commonest kind of call, and it
  produces a wall of "no part named `question`" errors while writing. With
  one part, the label cannot be ambiguous.
- **Fix:** a call with exactly one part may take its argument unlabelled.
  Labels stay required with two or more parts.

  ```text
  -- before
  check isReadable(post: question) otherwise NotFound
  check Rostering.isActiveStudent(user: learner) otherwise NotFound
  -- after
  check isReadable(question) otherwise NotFound
  check Rostering.isActiveStudent(learner) otherwise NotFound
  ```

### 8. Request names share a namespace with variables

- **What:** a request name collides with a variable of the same name. Q10
  had to become `latestSubmission` because of a local `latest`.
- **Where:** commons has requests whose natural names are everyday variable
  names: late-days `Grant` (and `grant = Roling.grant(…)` in C8), `List`,
  `Balance` (C16), `Latest`, `Attempts`, `Policy`.
- **Why it matters:** compositions never call a request, so the clash buys
  nothing. Students get a confusing error far from its cause. The draft's
  wording ("a name cannot be bound twice in one body") also leaves open
  whether the clash is app-wide.
- **Fix:** requests have their own namespace. They must be unique among
  requests, and nothing else changes. Q10 could then be `latest`.

### 9. Adding one field to a query's row repeats every field

- **What:** a view that adds one field to a query's row lists every other
  field twice, once in the header and once in `include`.
- **Where:** C17 theTasksIn (9 fields twice), theTasksAssignedTo,
  theStaffNotesOn (10), theNotesShownTo, C19.
- **Why it matters:** this is tedium, not risk, because the build checks both
  lists. It is the one place where v11 is barely shorter than the original.
- **Fix:** `include all from t` names every header field the body has not
  named otherwise, and `t` must have each one. The header stays the one full
  list.

  ```text
  -- before
    include title, details, startsAt, endsAt, assignee, state, overdue, createdAt, updatedAt from t
  -- after
    include all from t
  ```

### 10. A field named like an input is filled by the input, without a word

- **What:** a header field with an input's name is bound by that input. An
  `include` that also names it is an error ("bound twice").
- **Where:** C19 (`user`); theStaffNotesOn (`learner`, where this is what is
  wanted).
- **Why it matters:** the reader cannot see where the field comes from.
  Where the column and the input differ, the author cannot take the column.
- **Fix:** leave the rule (it is handy for `learner`). Add a hint to the
  error: "`user` is already the input `user`; leave it out of `include`, or
  rename the input".

### 11. One `NotFound` code can have two sources that must be spelled alike

- **What:** a concept's deliberate refusal must spell the generated
  `<Part>NotFound` exactly, and that name follows a part name.
- **Where:** C5 MarkRead and Dismiss.
- **Why it matters:** renaming a part (`notification` to `n`) silently
  splits one client code into two.
- **Fix:** leave the rule. The build checks that a concept's declared
  `<X>NotFound` matches a code generated for the same action, and says so
  when it does not.

### 12. A list expression takes only one `each`

- **What:** counting over a two-level join needs a helper view with an
  unused field.
- **Where:** C18 theStaffDashboardCounts.
- **Why it matters:** it is tedious but rare (one place in commons).
- **Fix:** allow several `each` clauses in one list expression:

  ```text
  lateDayUses = count(each s in Rostering.getActiveStudents()
                      each u in Banking.getUses(learner: s.user) where u.status is Applied)
  ```

  Or leave it: a helper view is acceptable for one case.

### 13. Wire names `answer` and `count`

- **What:** `answer` is an input and a step word in the same request, and
  `count` is a field and a list function.
- **Where:** C6 AcceptAnswer and theResolutionOf; C3.
- **Fix:** leave it. The contextual rule worked in every case I wrote, and
  after one reading the eye separates `answer (…)` at the start of a step
  from `answer` as a value.

### 14. Two ways to require a session without using the user

- **What:** `check exists activeUser(session) otherwise Unauthorized` and
  `user = activeUser(session) otherwise Unauthorized` with `user` unused both
  work.
- **Where:** C11 OpenList, and Logout.
- **Fix:** leave the grammar. Pick one form in teaching material (bind
  `user` always), and do not warn about an unused name on that line.

### 15. Small header oddities

- **What:** in a header, `:` is a type (`user: UserKey`), while two lines
  below it is a part label (`user: subject`). `=` gives a default
  (`title = ""`). A long header cannot put `at "/path"` on its own line,
  because only `and`, `or`, `otherwise`, and `on` continue a line.
- **Where:** C8, C11, C12, C10 (gradesScoreCriterion), C13.
- **Fix:** leave `:` and `=`, which case and position make readable. Add `at`
  to the words that continue a line, in request headers only:

  ```text
  request gradesScoreCriterion(session, learner, item, criterion, points, feedback)
      at "/grades/score-criterion"
  ```

### 16. The generic part names of a reused concept show on every call

- **What:** calls on a renamed instance use the base concept's part names:
  `TaskLists.assign(item: task, category: list)`,
  `TaskLists.getCategoryDetail(category: list)`.
- **Where:** C11, C12, C17.
- **Fix:** leave it. This is concept reuse working as designed, and the
  labels tell the reader which part is which.

---

## Part 3. The five changes I would make first

1. **`optional` fields in view headers** (item 1). A lookup that gives an
   `optional` field keeps the row; any other lookup drops it. The build
   requires `optional` on every field that can be null. This removes the
   largest source of silent wrong answers.
2. **A several-column action output cannot be answered or passed whole**
   (item 2): pick a column or take it apart, with a hint naming the columns.
   Also correct the draft's claim that the type checker points to every use.
3. **Make generated `NotFound` exits in conditions visible and avoidable**
   (item 3): `x in Concept.Set` narrows in `and` / `or`, and there is a hint
   on each condition line that can answer a generated code.
4. **A local name for a request input** (item 4): `user as target`, so
   `user` can stay the caller and the habitual permission line stays right.
5. **Answers that differ only by missing fields unify, with nulls** (item 5),
   together with types on view header fields for fields bound only to
   `none`.

Next in line: taking a lookup apart with `(a, b) = … otherwise …` (item 6),
unlabelled one-part calls (item 7), and a separate namespace for requests
(item 8).

## Overall view

Yes, I would be glad to teach it, once the first two changes are in.

Requests are the strong part. Every request I wrote reads top to bottom as a
list of reasons to stop, followed by what happens. The self-or-staff reads
(C16), the cross-item check (C10), and AcceptAnswer (C6) are shorter and
clearer than their prose descriptions. Letting an answer field take a
query's rows makes about a third of commons' formers disappear. The syntax
itself never got in my way.

What worried me is not syntax. It is two places where a value's shape or a
row's presence is decided implicitly:

- whether a view row survives a missing lookup (item 1);
- whether a name holds a value or a row (item 2).

In both cases the wrong choice compiles and answers something plausible.
Those are the mistakes students make and cannot debug. Each fix moves the
decision to a place the reader already looks: the view header, or the
column picked on the line.
