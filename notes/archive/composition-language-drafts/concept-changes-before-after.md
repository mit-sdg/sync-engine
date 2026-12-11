# Commons' concepts under the composition language: before and after

Rewriting all of Commons in the composition language (draft v11,
`language-v11.md`) showed that some of Commons' **concepts**, not the
language, need small changes. The two completeness sweeps
(`sweep-forum.md`, `sweep-access-course-tasks.md`) marked 79 compositions as
needing a "concept-side change". This document shows those changes, one kind
at a time, before and after.

## In short

Most of the changes come from one difference. In Commons, every identity is a
plain string. A string can stand for a user, for the word `"forum"`, or for
a username typed into a form. In the new engine, an identity has a kind and
the engine checks it, so the places where Commons relied on "any string will
do" have to say what they mean.

| # | Change | Compositions that use it | Need more than a line-for-line rewrite | Client-visible? |
| ---: | --- | ---: | ---: | --- |
| 1 | The forum becomes an identity (Hosting); Roling and Pinning take it as a context | 40 | 29, one argument each (the other 11 are negated twins that v11 drops anyway) | **Yes** with typed contexts (pins, roles API); no with value-typed role contexts |
| 2 | Sessioning takes a token value, not a session identity | 5 | 5 | No |
| 3 | Concepts drop their own "not found" refusals; the engine generates `<Part>NotFound` | 54 | 6 | One new refusal (MoveSection) |
| 4 | Queries: `optional` for lookups, always answering for true/false and counts | 9 | 2 | No |
| 5 | Strings for closed sets become classifications; open sets stay strings | 16 | 16, one value name each (4 of them depend on a judgment call) | **Yes**: the spelling of status values, if it follows SSF |
| 6 | Course records: typed identities or value keys for learners and items | 45 | 31 (sweep) | **Yes** with typed identities, for strings that are not identities |
| 7 | Task lists: a Profiling lookup by member references | 8 | 4 | No |
| 8 | Changes the language made unnecessary | 7 | 0 | No |

How the counts were made: Commons has 355 named compositions in
`~/Dev/commons/src/compositions/` (184 endpoints, 75 formers, 55 views, 41
reactions). A composition counts for a kind when its body uses the part of a
concept that changes: it names the forum, calls the action, calls the query,
and so on. Reaction triggers are not counted as calls. One composition can
count for several kinds; 144 of the 355 count for at least one. The
"more than a line-for-line rewrite" column counts compositions whose v11 text
needs something extra because of the concept change, such as a handler line,
a membership test, or a different argument. Section 1 counts the 11 negated
twins (`mayNotModerate` and others) that v11 drops anyway. The sweeps' 79 is
smaller than the sum of the first column, because the sweeps counted a
composition only when it could not be written without the change.

Three of the kinds reach clients:

- **The forum's identity** (section 1), if role contexts are typed: the
  frontend sends `context: "forum"` in eight calls and grants roles by the
  name typed into a form.
- **Classification values on the wire** (section 5): SSF spells them in
  lowercase (`"published"`). Commons answers `"PUBLISHED"`, and the frontend
  compares those strings 73 times.
- **Course records with typed identities** (section 6): the frontend's grade
  form sends `evidence: ""`. That is not an identity, so it would be refused
  as `BadInput`.

Every other change keeps the answers that Commons clients receive today. Error
codes change spelling throughout (`POST_NOT_FOUND` becomes `PostNotFound`).
That is a language-wide convention, translated at the HTTP edge, and is not
repeated below.

## Conventions in this document

- **Before** quotes Commons exactly, with file and line numbers, from
  `~/Dev/commons` at commit `78d7167`. Concept specifications are in
  `design/concepts/`, the application file is `design/application.md`, and
  compositions are in `src/compositions/`. None of these files has local
  changes.
- **After, concepts** are written in our `.concept` format
  (`notes/spec/01-concept-file.md`, `02-actions-and-queries.md`). Only the
  parts that change are shown, with enough context to read them on their own.
  Signatures have no space before the parenthesis. Commons' types become
  value types named for what they hold (`Time`, `Flag` for true/false,
  `Capability`), as SSF infers them. Queries lose the leading `_`. Actions
  keep Commons' outputs, even outputs that only return an input.
- **After, compositions** follow draft v11 strictly. They use the shared
  declarations of `language-v11-examples.md` (`activeUser`, `isIntact`, the
  role constants), and one more view, Commons' `readable`:

  ```text
  view isReadable(post)
    post in Posting.Posts
    isIntact(item: post)
  ```

---

## 1. The forum as an identity

**What it is for.** Commons grants course-wide roles "in the forum". It does
this by passing the string `"forum"` where Roling expects a context. The
application file binds Roling's context to conversations, so `"forum"` is a
value that no concept owns. It works only because every Commons identity is a
string. In the new engine a context must be an identity of the bound kind,
so the forum needs an owner. A one-member concept, Hosting, owns it and
creates it at startup. Roling's and Pinning's contexts then become "the forum
or a conversation".

The access sweep disagrees on one point. Commons' public roles API
(`/roles/grant`, `/roles/revoke`, `/roles/forUser`, `/roles/can`) accepts
*any* context string and *any* user reference, including a username. A closed
"forum or conversation" type cannot carry those. Its alternative is to keep
Roling's contexts and users as text keys. Both options are shown below.

### Before

`design/concepts/Roling.md`, lines 19–38:

````text
```types
external User
  An application-owned identity used in the user role.

external Context
  An application-owned identity used in the context role.
```

## State

```state
a set of Roles with
  a name         String
  a capabilities Strings

a set of Grants with
  a user    User
  a context Context
  a role    Role
```
````

`design/concepts/Roling.md`, lines 106–107, and 139–141:

```text
_hasCapability (user: String, context: String, capability: String) : one (allowed: Boolean)
  answers whether a Role granted to the User in the Context contains the capability
```

```text
_denotedRole (ref: String) : one (role: String)
  answers the existing Role denoted by an identifier or exact name
  answers ref itself as the Role when neither matches
```

`design/application.md`, lines 93–95, 115–117, and 168–172:

```text
instantiate Pinning with
  Item is Posting.Post
  Scope is Conversing.Conversation
```

```text
instantiate Roling with
  User is Authenticating.User
  Context is Conversing.Conversation
```

```text
valid owners. Roling also receives the reserved application-wide context
`forum`; because that value is a Commons constant rather than a concept-owned
identity, it has no second type binding. Role-management endpoints can store
other opaque context strings, but built-in policy interprets only `forum` and
conversation identities. Sessioning evaluates session expiry against the current instant.
```

`src/compositions/access/capabilities.ts`, line 1:

```ts
export const FORUM = "forum";
```

### After, option A: the forum is an identity (as in the v11 examples)

A new concept:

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

Roling and Pinning do not change, apart from typed signatures. Their bindings
change:

```text
-- Roling.concept (the parts that matter here)

concept Roling [User, Context]

state
  a set of Roles with
    a unique Name
    a capabilities set of Capability

  a set of Grants with
    a User
    a Context
    a Role

actions
  grant(User, Context, Role) : (Grant)
    refuses GrantAlreadyExists when the user already holds the role in the context

queries
  hasCapability(User, Context, Capability) : (allowed: Flag)
  hasCapabilityHolder(Context, Capability) : (present: Flag)
  getRoles(User, Context) : many (Role)
```

```text
-- app.sync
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

`_denotedRole` is no longer needed: the roles API takes a role identity.

### After, option B: value-typed role contexts (the access sweep)

Roling's course instance stores text keys instead of identities. The task-list
instance keeps its typed context, so it cannot be the same binding of the same
concept. Either it becomes a second concept, or the language lets a parameter
be bound to a value type. v11 has neither (see "Not settled" at the end).

```text
-- Roling.concept, course instance (the parts that change)

concept Roling

state
  a set of Grants with
    a UserKey          -- a user's identity written as text, or any other reference
    a ContextKey       -- "forum", a conversation's identity as text, or any key
    a Role

queries
  hasCapability(UserKey, ContextKey, Capability) : (allowed: Flag)
  hasCapabilityHolder(ContextKey, Capability) : (present: Flag)
  getRoles(UserKey, ContextKey) : many (Role)
  roleDenoted(ref: RoleRef) : optional (Role)
    the role whose identity is written as ref, or else the role named ref
```

```text
-- Authenticating.concept (one new query)

queries
  denotedUserKey(ref: UserRef) : (UserKey)
    the key of the user whose identity is written as ref, or else whose username
    is ref; otherwise ref itself
```

Hosting is then optional. Built-in policy can pass the literal key `"forum"`.

### Compositions

**PinItem** (option A). Its scope is a conversation, or `"forum"` for a
forum-wide pin.

Before: `src/compositions/forum/pins.ts`, lines 21–46, and its policy view,
`src/compositions/access/policy.ts`, lines 214–220:

```ts
export const PinItem = endpoint(
  "/pins/pin",
  ({ session, item, scope, priority, user, at, pin }) =>
    receive({ session, item, scope, priority }).then(
      where(
        now(at),
        activeUser({ session }).is({ user }),
        mayPinInScope({ user, scope }),
        readable({ post: item }),
      )
        .then(Pinning.pin({ item, scope, priority, at }).responds({ pin }))
        .then(respond({ pin }))
        .named("success"),
      where(activeUser({ session }).is({ user }), mayNotPinInScope({ user, scope }))
        .then(respond({ error: "FORBIDDEN" }))
        .named("forbidden"),
      where(
        activeUser({ session }).is({ user }),
        mayPinInScope({ user, scope }),
        notReadable({ post: item }),
      )
        .then(respond({ error: "NOT_FOUND" }))
        .named("hidden"),
    ),
  { input: { required: ["session", "item", "scope", "priority"] } },
);
```

```ts
export const mayPinInScope = view(
  "(user) may pin in (scope)",
  ({ user, scope }, _outputs, _bindings) => [
    where(Roling._hasCapability({ user, context: scope, capability: "pin" }).is({ allowed: true })),
    where(Roling._hasCapability({ user, context: FORUM, capability: "pin" }).is({ allowed: true })),
  ],
).holds();
```

After:

```text
view mayPinIn(user, scope)
  Roling.hasCapability(user, context: scope, capability: "pin")
    or Roling.hasCapability(user, context: Hosting.forum(), capability: "pin")

request pinItem(session, item, scope, priority) at "/pins/pin"
  user = activeUser(session) otherwise Unauthorized
  check mayPinIn(user, scope) otherwise Forbidden
  check isReadable(post: item) otherwise NotFound
  pin = Pinning.pin(item, scope, priority, at: now)
  answer (pin)

request getForum() at "/forum"
  answer (forum: Hosting.forum())
```

`scope` takes Pinning's type, `Hosting.Forum or Conversing.Conversation`,
which is also Roling's context type, so it passes straight through. The new
`getForum` request is how a client learns the forum's identity.

**GrantRole**, in both options.

Before: `src/compositions/access/roles.ts`, lines 39–56:

```ts
export const GrantRole = endpoint(
  "/roles/grant",
  ({ session, user, context, role, actor, subject, resolved, grant }) =>
    receive({ session, user, context, role }).then(
      where(
        activeUser({ session }).is({ user: actor }),
        mayAdminister({ user: actor }),
        Authenticating._denotedUser({ ref: user }).is({ user: subject }),
        Roling._denotedRole({ ref: role }).is({ role: resolved }),
      )
        .then(Roling.grant({ user: subject, context, role: resolved }).responds({ grant }))
        .then(respond({ grant }))
        .named("success"),
      where(activeUser({ session }).is({ user: actor }), mayNotAdminister({ user: actor }))
        .then(respond({ error: "FORBIDDEN" }))
        .named("forbidden"),
    ),
);
```

After, option A (typed):

```text
view mayAdminister(user)
  Roling.hasCapability(user, context: Hosting.forum(), capability: "administer")
    or not Roling.hasCapabilityHolder(context: Hosting.forum(), capability: "administer")

request grantRole(session, user, context, role) at "/roles/grant"
  actor = activeUser(session) otherwise Unauthorized
  check mayAdminister(user: actor) otherwise Forbidden
  grant = Roling.grant(user, context, role)
  answer (grant)
```

After, option B (value keys):

```text
constant forumKey = "forum"
computation userKey(user: Authenticating.User) : (key: Roling.UserKey)

view mayAdminister(user)
  Roling.hasCapability(user: userKey(user), context: forumKey, capability: "administer")
    or not Roling.hasCapabilityHolder(context: forumKey, capability: "administer")

request grantRole(session, user, context, role) at "/roles/grant"
  actor = activeUser(session) otherwise Unauthorized
  check mayAdminister(user: actor) otherwise Forbidden
  subject = Authenticating.denotedUserKey(ref: user)
  resolved = Roling.roleDenoted(ref: role) otherwise RoleNotFound
  grant = Roling.grant(user: subject, context, role: resolved)
  answer (grant)
```

In option B, every composition that names the forum (18 of them, once the
negated twins are dropped) converts the signed-in user with `userKey`, and a
conversation used as a context is converted the same way.

### The trade-off

| | A: the forum is an identity | B: value-typed role contexts |
| --- | --- | --- |
| What Roling holds | identities: a user, and the forum or a conversation | text keys |
| What the build checks | a context is a forum or a conversation; a user is a user | nothing: any text is a context |
| Built-in checks | `context: Hosting.forum()` | `user: userKey(user), context: forumKey` |
| Roles API | takes identities; a username, a role name, or `"forum"` answers `BadInput` | unchanged: any reference, any context key |
| New in the language | nothing (`when started` is in v11) | a way to write an identity as text (`userKey`, `denotedUserKey`, `roleDenoted`), and a second Roling binding for task lists |
| Clients | must change (below) | no change |

My lean is A. It is what the v11 examples use, the build checks it, and the
only client of the roles API is Commons' own frontend. B keeps a feature
(roles in arbitrary contexts) that no built-in policy reads (application.md,
line 171). It is still a judgment call: B is the conservative choice if the
roles API is treated as a public contract.

### What a client would notice

With **A**, these requests change:

- The five pin endpoints (`/pins/pin`, `/pins/unpin`, `/pins/setPriority`,
  `/pins/forScope`, `/pins/isPinned`): a forum-wide scope is the forum's
  identity, not `"forum"`. The frontend pins only in conversations
  (`frontend/src/components/forum/thread-view.tsx:72`), so only tests send
  `"forum"`.
- The four role endpoints: `context: "forum"` is sent in eight calls
  (`frontend/src/lib/auth.tsx:14,39`, `lib/loaders.ts:88`,
  `components/site-header.tsx:73`, `components/require-course-staff.tsx:20`,
  `app/page.tsx:366`, `app/admin/page.tsx:266,311,330`). Each would first ask
  `/forum`. The admin page grants by whatever is typed
  (`app/admin/page.tsx:309–313`): a username and a role name. That form
  would resolve them first, as the roster page already does before linking
  (`app/staff/roster/page.tsx:387–390`, through `/users/resolve`).
- One new request, `/forum`.

With **B**, clients notice nothing.

---

## 2. Sessioning takes a token value

**What it is for.** In Commons a session's identity is its credential: a
random UUID that the client keeps in a cookie and sends back. In the new
engine identities are sequential, so a client could guess one (v11, section
5: "no permission may depend on an identity being unguessable"). So the
credential becomes a separate **token value**, drawn from a secure random
source and stored as a unique field of the session. Requests look a session
up by its token. An unknown or expired token reads as no user. (Ending
expired sessions on a timer, instead of in a guard that runs before every
request, is a separate change that has already been accepted.)

### Before

`design/concepts/Sessioning.md`, lines 23–25, 33–51, and 57–63:

```text
a set of Sessions with
  a user User
  an expiresAt Date
```

```text
start(user: User, at?: Date) : return (session: Session, expiresAt: Date)
  where true
  then
    add a new session with user and expiresAt one day after at
    return session, expiresAt

end(session: Session) : return (session: Session)
  where session in sessions
  then
    delete session
    return session
  where session not in sessions
  then
    refuse SESSION_NOT_FOUND "There is no such session."
endAllForUser(user: User) : return (user: User)
  where true
  then
    delete every session standing for user
    return user
```

```text
_getUser (session: String, at?: Date) : optional (user: String)
  answers the Session's User only while at is before its expiry
  answers no row for an unknown or expired Session

_isExpired (session: String, at: Date) : one (expired: Boolean)
  answers true when the retained Session has reached or passed its expiry
  answers false for an unknown or unexpired Session
```

### After

```text
-- Sessioning.concept

concept Sessioning [User]

purpose
  Give a user a session that identifies them until it ends or expires.

principle
  Maya signs in and receives a token that expires one day later. Before
  expiry, each request carrying the token is hers. Ending the session makes
  the token unknown; ending it again is refused.

state
  a set of Sessions with
    a User
    a unique Token
    an expiresAt Time

actions
  start(User, at: Time) : (session: Token, expiresAt: Time)
    adds a session with a new token from the secure random source,
    expiring one day after at
  end(session: Token) : (session: Token)
    refuses SessionNotFound when no session has the token
  endAllForUser(User) : (User)

queries
  getUser(session: Token, at: Time) : optional (User)
    no row for an unknown token, or for a session that has expired by at
  isExpired(session: Token, at: Time) : (expired: Flag)
    false for an unknown token
```

`end` keeps its own `SessionNotFound`. A token is a value, not one of
Sessioning's identities, so the engine does not generate a refusal for it.
The part names stay `session`, so compositions and the wire still say
`session`.

### Compositions

Before: `src/compositions/access/session.ts`, lines 7–9, and
`src/compositions/access/auth.ts`, lines 105–120:

```ts
export const activeUser = view("the active user of (session)", ({ session }, { user }, _bindings) =>
  where(Sessioning._getUser({ session }).is({ user })),
).optional();
```

```ts
export const Login = endpoint(
  "/auth/login",
  ({ username, password, user, session, expiresAt, at }) =>
    receive({ username, password })
      .where(now(at))
      .then(Authenticating.authenticate({ username, password }).responds({ user }))
      .then(Sessioning.start({ user, at }).responds({ session, expiresAt }))
      .then(respond({ session, expiresAt, user })),
);

export const Logout = endpoint("/auth/logout", ({ session }) =>
  receive({ session })
    .where(activeUser({ session }))
    .then(Sessioning.end({ session }))
    .then(respond({ ok: true })),
);
```

After:

```text
view activeUser(session) : optional (user)
  user = Sessioning.getUser(session, at: now)

request login(username, password) at "/auth/login"
  user = Authenticating.authenticate(username, password)
  (session, expiresAt) = Sessioning.start(user, at: now)
  answer (session, expiresAt, user)

request logout(session) at "/auth/logout"
  check exists activeUser(session) otherwise Unauthorized
  Sessioning.end(session)
  answer (ok: true)
```

Five compositions call Sessioning: these three, `ChangePassword`
(`endAllForUser`), and the guard `InvalidSessionIsRejected`, which becomes
each request's first line (v11 examples, R12). The other compositions that
use `activeUser` (about 145) do not change.

A small difference from the v11 examples: their V1 writes
`Sessioning.getUser(session)` with no time. Here the time is passed (`at:
now`), as Commons' `_isExpired` already requires, so a query never reads a
clock. Which form the engine wants is not settled.

### What a client would notice

Nothing. Login still answers `{ session, expiresAt, user }`, and `session` is
still an opaque string. An expired token answers `Unauthorized`, as before.

---

## 3. Concepts drop their own "not found" refusals

**What it is for.** When an action takes one of its own concept's identities,
the engine checks membership at the call, before the concept's code runs. A
non-member is refused with a generated code named after the part:
`post: Post` gives `PostNotFound`, and `parent: Node` gives `ParentNotFound`
(v11, section 5). So the concept no longer declares or implements that case.
Its code never sees a non-member. Refusals about something other than "this
identity is not one of mine" stay, such as "this user has no profile" or
"this assignee holds no release".

Commons declares 57 `*_NOT_FOUND` refusals:

| Outcome | Refusals | Generated code |
| --- | --- | --- |
| **Dropped; the generated code has the same name** | `Posting.edit`, `delete`; `Conversing.remove`; `Categorizing.renameCategory`, `assign`, `deleteCategory`; `Tagging.addTag`, `deleteTag`; `Tasking.retime`, `assign`, `release`, `complete`, `reopen`, `cancel`; `Noting.revise`, `resolve`, `archive`, `restore`, `acknowledge`; `Itemizing.reviseCriterion`, `removeCriterion`; `Rostering.updateSection`, `claimSeat`, `dropSeat`, `reinstateSeat`, `moveSection` (seat); `Submitting.withdraw`, `restore`; `Assigning.revise`, `publish`, `archive`, `assign`; `Roling.grant`, `ensureGrant` (34) | `PostNotFound`, `NodeNotFound`, `CategoryNotFound`, `TagNotFound`, `TaskNotFound`, `NoteNotFound`, `CriterionNotFound`, `SectionNotFound`, `SeatNotFound`, `SubmissionNotFound`, `AssignmentNotFound`, `RoleNotFound` |
| **Dropped; the generated code has a different name** | `Conversing.reply` (`PARENT_NODE_NOT_FOUND`); `Mailing.markSent` (`MAIL_NOT_FOUND`) (2) | `ParentNotFound`; `MessageNotFound` |
| **Kept, now only for a member** | `Notifying.markRead`, `dismiss`: another person's notification, refused with the same code to hide it (2) | `NotificationNotFound` for a non-member |
| **Kept: not about the concept's own identity** | `Profiling` ×3 (keyed by user); `Grading` ×4 (learner and item); `Itemizing` `GRADE_ITEM_NOT_FOUND` ×2 (item); `Banking` ×2; `Assigning` `RELEASE_NOT_FOUND` ×2; `Roling.revoke` `GRANT_NOT_FOUND`; `Reacting`, `Bookmarking`, `Flagging`, `Resolving` ×1 each; `Sessioning.end` (a token) (19) | — |

There is a second effect. Some actions take an identity of their own that
Commons never checked, or answered with a different code when it was
unknown. These calls now get a generated refusal first:

| Action and part | Commons answered | Now |
| --- | --- | --- |
| `Tagging.removeTag(tag)`, an unknown tag | `TAG_NOT_APPLIED` | `TagNotFound` |
| `Assigning.setDueOverride` and `clearDueOverride` (`assignment`), an unknown assignment | `RELEASE_NOT_FOUND` | `AssignmentNotFound` |
| `Roling.revoke(role)`, an unknown role | `GRANT_NOT_FOUND` | `RoleNotFound` |
| `Inviting.verify` and `claim` (`invitation`), an unknown invitation | `INVITATION_INVALID` | `InvitationNotFound` |
| `Rostering.moveSection(section)`, an unknown section | stored it | `SectionNotFound` (new) |

54 compositions call one of these actions (39 requests, 15 reactions). In 48
of them nothing changes: either the generated code is Commons' code, or the
composition checks first, or the call is in a reaction whose trigger rules
the case out. Six need a line:

- **RemoveTag, SetDueOverride, ClearDueOverride, RevokeRole, AcceptInvitation:**
  one `on` handler that answers Commons' code. AcceptInvitation is example Q6
  in the v11 examples; RevokeRole depends on section 1.
- **MoveSection:** a new refusal (below).
- **ReplyToThread** also meets a different name (`ParentNotFound`). It
  already looks the parent up first and answers `ParentNodeNotFound` itself
  (v11 examples, Q4).

### Before

`design/concepts/Tagging.md`, lines 47–65:

```text
addTag(target: Target, tag: Tag) : return (target: Target)
  where tag in tags and tag not in target's applied
  then
    append tag to target's applied
    return target
  where tag not in tags
  then
    refuse TAG_NOT_FOUND "There is no such tag."
  where tag in target's applied
  then
    refuse TAG_ALREADY_APPLIED "This tag is already applied to the target."
removeTag(target: Target, tag: Tag) : return (target: Target)
  where tag in target's applied
  then
    remove tag from target's applied
    return target
  where tag not in target's applied
  then
    refuse TAG_NOT_APPLIED "This tag is not applied to the target."
```

`design/concepts/Assigning.md`, lines 141–148:

```text
setDueOverride(assignment: Assignment, assignee: Assignee, dueAt: Date) : return (release: Release)
  where a release has this assignment and assignee
  then
    set release's dueOverride to dueAt
    return release
  where no release has this assignment and assignee
  then
    refuse RELEASE_NOT_FOUND "This assignee holds no release of this assignment."
```

### After

```text
-- Tagging.concept (actions)

concept Tagging [Target]

actions
  addTag(Target, Tag) : (Target)
    appends the tag to the target's applied tags
    refuses TagAlreadyApplied when the tag is already applied to the target
  removeTag(Target, Tag) : (Target)
    refuses TagNotApplied when the tag is not applied to the target
  deleteTag(Tag) : (Tag)
    removes the tag from every target, then deletes it
```

```text
-- Assigning.concept (one action)

concept Assigning [Author, Assignee, Section]

actions
  setDueOverride(Assignment, Assignee, dueAt: Time) : (Release)
    refuses ReleaseNotFound when the assignee holds no release of the assignment
```

Neither concept mentions an unknown tag or an unknown assignment any more.
`removeTag` given an unknown tag is refused with `TagNotFound` before
Tagging's code runs. `setDueOverride` given an unknown assignment is refused
with `AssignmentNotFound`, even though Commons answered `RELEASE_NOT_FOUND`
there.

### Compositions

**RemoveTag.** Before: `src/compositions/forum/tags.ts`, lines 63–73:

```ts
export const RemoveTag = endpoint("/tags/remove", ({ session, target, tag, untagged }) =>
  receive({ session, target, tag }).then(
    where(activeUser({ session }), readable({ post: target }))
      .then(Tagging.removeTag({ target, tag }).responds({ target: untagged }))
      .then(respond({ target: untagged }))
      .named("success"),
    where(activeUser({ session }), notReadable({ post: target }))
      .then(respond({ error: "NOT_FOUND" }))
      .named("hidden"),
  ),
);
```

After:

```text
request removeTag(session, target, tag) at "/tags/remove"
  check exists activeUser(session) otherwise Unauthorized
  check isReadable(post: target) otherwise NotFound
  Tagging.removeTag(target, tag)
    on TagNotFound: fail TagNotApplied
  answer (target)
```

**SetDueOverride.** Before: `src/compositions/course/assignments.ts`, lines
404–416:

```ts
export const SetDueOverride = endpoint(
  "/assignments/set-due-override",
  ({ session, assignment, assignee, dueAt, user, release }) =>
    receive({ session, assignment, assignee, dueAt }).then(
      where(activeUser({ session }).is({ user }), mayManageAssignments({ user }))
        .then(Assigning.setDueOverride({ assignment, assignee, dueAt }).responds({ release }))
        .then(respond({ release }))
        .named("success"),
      where(activeUser({ session }).is({ user }), mayNotManageAssignments({ user }))
        .then(respond({ error: "FORBIDDEN" }))
        .named("forbidden"),
    ),
);
```

After:

```text
request setDueOverride(session, assignment, assignee, dueAt) at "/assignments/set-due-override"
  user = activeUser(session) otherwise Unauthorized
  check mayManageAssignments(user) otherwise Forbidden
  release = Assigning.setDueOverride(assignment, assignee, dueAt)
    on AssignmentNotFound: fail ReleaseNotFound
  answer (release)
```

The handler is a choice. Keeping Commons' code means a client cannot tell "no
such assignment" from "not assigned to this student", which is probably what
Commons intended. Dropping the handler would answer the more precise
`AssignmentNotFound`. Both are one line. (The access sweep writes the same
thing as `check assignment in Assigning.Assignments otherwise
ReleaseNotFound`.)

### What a client would notice

Nothing, with the handlers above, except in one case. `/roster/move-section`
with a section that does not exist now answers `SectionNotFound`. Commons
stored the unknown section on the seat. This is a behavior change, and I
think it is the right one. It cannot be hidden by ignoring the refusal,
because a refused action has not run. If the old behavior must be kept,
`section` has to become a value key (section 6).

---

## 4. Queries: `optional` lookups and always-answering queries

**What it is for.** In our format a query says whether it can find nothing.
A **lookup** is `optional` (`getPost(Post) : optional (…)`). It finds
nothing for a post that does not exist, and each caller says what that means
(`otherwise NotFound`, `otherwise none`). A query that **always answers**,
such as a true/false check, a count, or a balance, is written `: (…)`. The
caller can use it as a plain condition, and `not` is safe on it.

Commons already makes this distinction for nearly every query (`optional`,
`one`, `many`). Three things change:

1. **"Always answers" now means "for a member".** A `: (…)` query given a
   non-member of its own concept's sets fails the request with
   `<Part>NotFound` (v11, section 5). Three Commons queries promise to answer
   `false` for an unknown member: `Conversing._hasChildren`,
   `Posting._isMentioned`, and `Assigning._isAssigned`. That half of their
   promise goes. Callers that might pass an unknown identity test
   membership first.
2. **"One row, with blanks or a made-up value" becomes `optional`.**
   `Authenticating._resolveIdentity` answers both fields as null when nothing
   matches. `_denotedUser` and `Roling._denotedRole` answer the input itself.
   The first becomes an `optional` query. The other two follow section 1:
   option A drops them, option B makes them `optional` or key-valued.
3. **Optional columns** (`editedAt: Date|Null`) become optional parts
   (`editedAt: optional Time`). This only changes how they are written.

Nine compositions call one of the queries in points 1 and 2 (three more in
section 1). Seven pass a member they have just found, so nothing changes.
Two change: GetAssignment and ResolvePublicUser.

### Before

`design/concepts/Conversing.md`, lines 108–110; `design/concepts/Assigning.md`,
lines 163–165 and 179–180; `design/concepts/Authenticating.md`, lines 102–104;
`design/concepts/Posting.md`, lines 62–64:

```text
_hasChildren (node: String) : one (present: Boolean)
  answers whether another Node has this Node as its parent
  answers false for an unknown Node
```

```text
_getDetail (assignment: String) : optional (detail: Assignment)
  answers the Assignment's authored fields, audience, status, and dates
  answers no row when the Assignment does not exist
```

```text
_isAssigned (assignment: String, assignee: String) : one (assigned: Boolean)
  answers whether the Assignee holds a release of the Assignment
```

```text
_resolveIdentity (ref: String) : one (user: String|Null, username: String|Null)
  answers the User denoted by an existing identifier, then an exact username, then a sole case-blind username match
  answers both fields as null when no User matches or several usernames match only by case
```

```text
_getPost (post: String) : optional (author: String, content: String, createdAt: Date, editedAt: Date|Null)
  answers the complete Post
  answers no row when the Post does not exist
```

### After

```text
-- Conversing.concept (queries)
queries
  hasChildren(Node) : (present: Flag)
    whether another node has this node as its parent

-- Assigning.concept (queries)
queries
  getDetail(Assignment) : optional (Title, Instructions, Kind, availableAt: Time,
      dueAt: Time, closeAt: optional Time, acceptsSubmissions: Flag, Audience,
      targets: set of Section, Status)
  isAssigned(Assignment, Assignee) : (assigned: Flag)
    whether the assignee holds a release of the assignment

-- Authenticating.concept (queries)
queries
  resolveIdentity(ref: Ref) : optional (User, Username)
    the user whose identity is written as ref, then the one with exactly that
    username, then the only one whose username matches ignoring case

-- Posting.concept (queries)
queries
  getPost(Post) : optional (Author, Content, createdAt: Time, editedAt: optional Time)
```

`getDetail` is shown with its columns, where Commons answers one nested
`detail`. The columns are the fields Commons' rule lists ("authored fields,
audience, status, and dates"). Our format does not say whether a long
signature may continue onto the next line; the wrapping here is for reading
only.

### Compositions

**GetAssignment.** A student reads an assignment released to them;
otherwise they get `null`. Before: `src/compositions/course/assignments.ts`,
lines 337–367:

```ts
export const GetAssignment = endpoint("/assignments/get", ({ session, assignment, user, detail }) =>
  receive({ session, assignment }).then(
    where(
      activeUser({ session }).is({ user }),
      isActiveStudent({ user }),
      Assigning._isAssigned({ assignment, assignee: user }).is({ assigned: true }),
      Assigning._getAssignments({}).is({ assignment, status: "PUBLISHED" }),
      theAssignment({ assignment }).is({ detail }),
    )
      .then(respond({ assignment: detail }))
      .named("found"),
    where(
      activeUser({ session }).is({ user }),
      isActiveStudent({ user }),
      Assigning._isAssigned({ assignment, assignee: user }).is({ assigned: false }),
    )
      .then(respond({ assignment: null }))
      .named("not-assigned"),
    where(
      activeUser({ session }).is({ user }),
      isActiveStudent({ user }),
      Assigning._isAssigned({ assignment, assignee: user }).is({ assigned: true }),
      no(Assigning._getAssignments({}).is({ assignment, status: "PUBLISHED" })),
    )
      .then(respond({ assignment: null }))
      .named("not-published"),
    where(activeUser({ session }).is({ user }), isNotActiveStudent({ user }))
      .then(respond({ error: "FORBIDDEN" }))
      .named("forbidden"),
  ),
);
```

After:

```text
request getAssignment(session, assignment) at "/assignments/get"
  user = activeUser(session) otherwise Unauthorized
  check Rostering.isActiveStudent(user) otherwise Forbidden
  if assignment in Assigning.Assignments and Assigning.isAssigned(assignment, assignee: user)
    if detail = Assigning.getDetail(assignment) where detail.status is Published
      answer (assignment: detail)
  answer (assignment: none)
```

The membership test is the new part. Without it, an unknown assignment would
fail the request with `AssignmentNotFound` at `isAssigned`, where Commons
answered `{ assignment: null }`. `and` evaluates left to right, so
`isAssigned` runs only for a member.

**ResolvePublicUser.** Before: `src/compositions/forum/profiles.ts`, lines
128–132:

```ts
export const ResolvePublicUser = endpoint("/users/resolve", ({ ref, user, username }) =>
  receive({ ref })
    .where(Authenticating._resolveIdentity({ ref }).is({ user, username }))
    .then(respond({ user, username })),
);
```

After:

```text
request resolvePublicUser(ref) at "/users/resolve"
  found = Authenticating.resolveIdentity(ref) otherwise none
  answer (user: found.user, username: found.username)
```

A field of a missing row is missing, so the answer is `{ user: null,
username: null }`, as in Commons.

### What a client would notice

Nothing.

---

## 5. Strings that become classifications, and strings that stay

**What it is for.** Commons passes about 70 fixed choices around as plain
strings, and the specifications never say which values are allowed
(`notes/ssf/05-classifications.md`). Where the set of values is **closed**,
such as a stage a member is in or a choice the concept itself acts on, it
becomes a classification (`a Status is Draft, Published, or Archived`). The
values are then declared, compositions compare against them by name
(`audience is Everyone`), and a typo is a build error. Where the set is
**open**, meaning the application or its users can add values without
changing the concept, it stays a string.

| Concept | Field | Becomes | Why |
| --- | --- | --- | --- |
| Assigning | status | `Status is Draft, Published, or Archived` | stages of a member (today three subsets) |
| Assigning | audience | `Audience is Everyone or Targets` | closed: Assigning's rule says "either everyone or targets" and acts on it |
| Assigning | release status | dropped | always `ASSIGNED`; it carries no information |
| Tasking | state | `State is Open, Done, or Canceled` | stages (today three subsets) |
| Rostering | seat status | `Status is Pending, Active, or Dropped` | stages (today three subsets) |
| Flagging | status | `Stage is Open, Upheld, or Dismissed` | stages (today three subsets) |
| Noting | status | `Status is Open, Resolved, or Archived` | stages; disclosure stays a plain subset |
| Grading | status | `Status is Draft, Released, or Excused` | stages |
| Banking, Submitting | use and submission status | classifications | stages |
| Notifying | kind (`"reply"`, `"mention"`, `"accepted"`) | stays text | open: a new feature adds a kind without touching Notifying, which "stores any string the application passes" |
| Inviting | channel (`"email"`) | stays text | open: Inviting does not act on the channel; Mailing does |
| Roling | role names, capabilities | stay text | open: administrators define them at runtime (`/roles/define`) |
| Reacting | kind | stays text | open: any reaction label |
| Assigning | kind | stays text | open: a label staff choose |
| Rostering | seat kind (`STAFF`, `STUDENT`) | **judgment call** (below) | |

There are two harder questions.

**Inputs.** A classification input is checked when the request is decoded,
so a bad value answers `BadInput` before any of the request's checks run
(`notes/ssf/05-classifications.md`: "Inputs are checked at the HTTP boundary,
before a flow starts"). Commons checks these inside the action, after the
permission checks:
- `ASSIGNMENT_AUDIENCE_INVALID` comes after `FORBIDDEN`;
- Flagging's `resolve` answers `VALIDATION_FAILED` for an outcome other than
  upheld or dismissed;
- Noting answers `INVALID_VISIBILITY`.

The sweeps keep these **inputs** as text, validated by the concept, and
classify only the state and the outputs. That keeps every answer and its
order. The simpler design types the inputs too and accepts that a client
sending an invalid value gets `BadInput` instead of `Forbidden` or the
concept's code. Only a buggy client sees the difference; the frontend picks
these values from fixed controls. I lean towards typing the inputs, but the
sweeps chose exact parity, and this is the lead designer's call.

**Rostering's seat kind.** The v11 examples (R14, R15) write `kind is Staff`,
which needs `a Kind is Staff or Student`. But Commons' import accepts any
text as a kind and defaults to `STUDENT`
(`src/concepts/rostering/rostering.mongo.ts:180`). A seat imported as `"TA"`
is then neither staff nor student. Closing the set means the import must
refuse or map other kinds. The access sweep keeps the kind open, for that
reason. If it stays open, the reactions compare `kind is "STAFF"`.

### Before

`design/concepts/Assigning.md`, lines 31–47 and 101–107:

```text
a set of Assignments with
  an author             Author
  a title               String
  an instructions       String
  a kind                String
  an availableAt        Date
  a dueAt               Date
  an optional closeAt   Date
  an acceptsSubmissions Bool
  an audience           String
  a targets Sections
  a createdAt           Date
  an optional updatedAt Date

a Draft     set of Assignments
a Published set of Assignments
an Archived set of Assignments
```

```text
publish(assignment: Assignment, at: Date) : return (assignment: Assignment, audience: String, targets: Sections, acceptsSubmissions: Bool)
  where assignment in draft
  then
    remove assignment from draft
    add assignment to published
    set assignment's updatedAt to at
    return assignment, audience, targets, acceptsSubmissions
```

`design/concepts/Flagging.md`, lines 52–63:

```text
resolve(target: Target, outcome: String) : return (target: Target)
  where outcome is neither "upheld" nor "dismissed"
  then
    refuse VALIDATION_FAILED "An outcome must be upheld or dismissed."
  where some flag in open has this target
  then
    remove every flag with this target from open
    add each of them to upheld if outcome is "upheld", or to dismissed if outcome is "dismissed"
    return target
  where no flag in open has this target
  then
    refuse FLAG_NOT_FOUND "There are no open flags on this."
```

### After

```text
-- Assigning.concept (state, and the outputs of publish)

concept Assigning [Author, Assignee, Section]

state
  a set of Assignments with
    an Author
    a Title
    an Instructions
    a Kind                                  -- open: a label staff choose
    an availableAt Time
    a dueAt Time
    an optional closeAt Time
    an acceptsSubmissions Flag
    an Audience is Everyone or Targets
    a targets set of Section
    a Status is Draft, Published, or Archived
    a createdAt Time
    an optional updatedAt Time

actions
  publish(Assignment, at: Time) : (Assignment, Audience, targets: set of Section, acceptsSubmissions: Flag)
    the draft becomes published
    refuses AssignmentNotDraft when the assignment is not a draft
```

With typed inputs, `createDraft` and `revise` take `Audience` and drop
`AssignmentAudienceInvalid`. With text inputs (the sweeps), they take
`audience: AudienceText` and keep `refuses AudienceInvalid when the text names
neither audience`.

```text
-- Flagging.concept (state and resolve)

concept Flagging [User, Target]

state
  a set of Flags with
    a reporter User
    a Target
    a Reason
    a createdAt Time
    a Stage is Open, Upheld, or Dismissed

actions
  resolve(Target, Outcome) : (Target)
    every open flag on the target becomes upheld or dismissed, as outcome says
    refuses ValidationFailed when outcome is neither "upheld" nor "dismissed"
    refuses FlagNotFound when the target has no open flags
```

Here `Outcome` is text (the sweeps' choice). With a typed input it would be
`an Outcome is Upheld or Dismissed` and `ValidationFailed` would go.

```text
-- Tasking.concept, Rostering.concept (state lines)

  a set of Tasks with
    …
    a State is Open, Done, or Canceled

  a set of Seats with
    …
    a Kind                                   -- open, or "is Staff or Student" (judgment call)
    a Status is Pending, Active, or Dropped
```

### Compositions

16 compositions compare a closed-set string. Twelve compare a status or the
audience (`"PUBLISHED"`, `"OPEN"`, `"ACTIVE"`, `"EVERYONE"`, `"APPLIED"`,
`"RELEASED"`, and others); four compare the seat kind (`"STAFF"`,
`"STUDENT"`; the judgment call above). Each comparison becomes a value name.

**PublishedAssignmentAssignsAudienceStudents.** Before:
`src/compositions/course/assignments.ts`, lines 102–116:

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

After (v11 examples, R13):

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

`Everyone` and `Targets` resolve against `Assigning.Audience`. A misspelling
is a build error, where `"EVERYONE "` in Commons would quietly match nothing.

**FlagResolve**, where the input stays text. Before:
`src/compositions/forum/moderation.ts`, lines 262–282:

```ts
export const FlagResolve = endpoint(
  "/flags/resolve",
  ({ session, target, outcome, user }) =>
    receive({ session, target, outcome }).then(
      where(activeUser({ session }).is({ user }), mayModerate({ user }), readable({ post: target }))
        .then(Flagging.resolve({ target, outcome }))
        .then(respond({ target }))
        .named("success"),
      where(activeUser({ session }).is({ user }), mayNotModerate({ user }))
        .then(respond({ error: "FORBIDDEN" }))
        .named("forbidden"),
      where(
        activeUser({ session }).is({ user }),
        mayModerate({ user }),
        notReadable({ post: target }),
      )
        .then(respond({ error: "NOT_FOUND" }))
        .named("hidden"),
    ),
  { input: { required: ["session", "target", "outcome"] } },
);
```

After:

```text
request resolveFlags(session, target, outcome) at "/flags/resolve"
  user = activeUser(session) otherwise Unauthorized
  check mayModerate(user) otherwise Forbidden
  check isReadable(post: target) otherwise NotFound
  Flagging.resolve(target, outcome)
  answer (target)
```

The text is the same either way. The difference is where a bad `outcome` is
answered: as `ValidationFailed` on the `Flagging.resolve` line (text input),
or as `BadInput` before the first line (typed input).

### What a client would notice

**The spelling of values in answers.** SSF sends classification values as
lowercase strings (`"published"`, `"open"`). Commons sends `"PUBLISHED"`,
`"OPEN"`, `"STAFF_ONLY"`, and the frontend compares those spellings 73 times
(for example `app/tasks/page.tsx`, `app/staff/assignments/page.tsx`,
`components/lms/student-notes.tsx`). Either the frontend changes, or the wire
form of a classification keeps Commons' spelling. SSF has not yet decided
the casing of multi-word values.

**Inputs**, only if they are typed: an invalid audience, outcome, or
visibility answers `BadInput` first.

---

## 6. Course data: value keys or typed identities

**What it is for.** Grading, Banking, Submitting, Itemizing, and Noting keep
records about a learner and an assignment. These come from other concepts
(Authenticating's users, Assigning's assignments). Commons already binds
them to those owners in its application file, but in Commons they are
strings. A request can therefore store anything there, including text that
is not an identity at all.

There are two options:

- **Typed identities** (the v11 examples' choice, as in Q10). Keep the
  parameters. A parameter is checked for **kind** only, never for
  membership (v11, section 5). So a well-formed identity of a user or
  assignment that does not exist is still accepted, as in Commons. Only text
  that is not an identity of the right kind answers `BadInput`.
- **Value keys** (the access sweep's choice). Learners and items become text
  keys inside these concepts, so any string is stored as before. Every join
  with a typed identity converts it (`learnerKey(user)`).

The access sweep marked 31 compositions here: 11 grade requests, 8 late-day
requests, 4 note requests, 6 submission compositions, CreateDraft (section
keys in `targets`), and MoveSection. 45 compositions use these five concepts
in all.

### Before

`design/concepts/Grading.md`, lines 22–26 and 38–47:

```text
external Learner
  An application-owned identity used in the learner role.

external Item
  An application-owned identity used in the item role.
```

```text
a set of Grades with
  a learner    Learner
  an item      Item
  an evidence  Evidence
  a grader     Grader
  a score      Number
  an outOf     Number
  a feedback   String
  an updatedAt Date
  an optional releasedAt Date
```

`design/concepts/Grading.md`, lines 70 and 164:

```text
record(learner: Learner, item: Item, evidence: Evidence, grader: Grader, score: Number, outOf: Number, feedback: String, at: Date) : return (grade: Grade)
```

```text
_getGrade (learner: String, item: String) : optional (grade: String, score: Number, outOf: Number, status: String, feedback: String)
```

`design/application.md`, lines 61–66:

```text
instantiate Grading with
  Grader is Authenticating.User
  Learner is Authenticating.User
  Item is Assigning.Assignment
  Criterion is Itemizing.Criterion
  Evidence is Submitting.Submission
```

### After, option A: typed identities

```text
-- Grading.concept (the parts that change)

concept Grading [Grader, Learner, Item, Criterion, Evidence]

state
  a set of Grades with
    a Learner
    an Item
    an optional Evidence
    a Grader
    a Score
    an outOf Score
    a Feedback
    an updatedAt Time
    a Status is Draft, Released, or Excused
    unique learner and item

actions
  record(Learner, Item, evidence: optional Evidence, Grader, Score, outOf: Score, Feedback, at: Time) : (Grade)
    refuses ScoreOutOfRange when the score is below zero or above outOf
    refuses GradeAlreadyReleased when the learner's grade for the item is released
    refuses LearnerExcused when the learner is excused from the item

queries
  getGrade(Learner, Item) : optional (Grade, Score, outOf: Score, Status, Feedback)
```

The application binding is unchanged. One fix comes with it: `evidence`
becomes optional. Commons' state requires it, yet GradesRecord defaults it to
`null`.

### After, option B: value keys

```text
-- Grading.concept (the parts that change)

concept Grading [Grader, Criterion, Evidence]

state
  a set of Grades with
    a LearnerKey          -- a learner as text: a user's identity written out, or any string
    an ItemKey            -- an assignment as text
    …

actions
  record(LearnerKey, ItemKey, evidence: optional Evidence, Grader, Score, outOf: Score, Feedback, at: Time) : (Grade)

queries
  getGrade(LearnerKey, ItemKey) : optional (Grade, Score, outOf: Score, Status, Feedback)
```

Banking, Submitting, Itemizing, and Noting change in the same way. Learner
and item drop out of the header, so SSF infers them as value types.

### Compositions

**GradesRecord.** Before: `src/compositions/course/grades.ts`, lines 248–289:

```ts
export const GradesRecord = endpoint(
  "/grades/record",
  ({ session, learner, item, evidence, score, feedback, user, maxPoints, at, grade }) =>
    receive({ session, learner, item, evidence, score, feedback }).then(
      where(
        now(at),
        activeUser({ session }).is({ user }),
        mayManageGrades({ user }),
        Itemizing._getItem({ item }).is({ maxPoints }),
      )
        .then(
          Grading.record({
            learner,
            item,
            evidence,
            grader: user,
            score,
            outOf: maxPoints,
            feedback,
            at,
          }).responds({ grade }),
        )
        .then(respond({ grade }))
        .named("success"),
      where(activeUser({ session }).is({ user }), mayNotManageGrades({ user }))
        .then(respond({ error: "FORBIDDEN" }))
        .named("forbidden"),
      where(
        activeUser({ session }).is({ user }),
        mayManageGrades({ user }),
        no(Itemizing._getItem({ item })),
      )
        .then(respond({ error: "GRADE_ITEM_NOT_FOUND" }))
        .named("missing-item"),
    ),
  {
    input: {
      required: ["session", "learner", "item", "score", "feedback"],
      defaults: { evidence: null },
    },
  },
);
```

After (the same text in both options; the inferred input types differ):

```text
request recordGrade(session, learner, item, optional evidence, score, feedback) at "/grades/record"
  user = activeUser(session) otherwise Unauthorized
  check mayManageGrades(user) otherwise Forbidden
  gradeItem = Itemizing.getItem(item) otherwise GradeItemNotFound
  grade = Grading.record(learner, item, evidence, grader: user, score,
                         outOf: gradeItem.maxPoints, feedback, at: now)
  answer (grade)
```

The difference shows where course data meets typed identities. In the
gradebook (v11 examples, F1), a roster row's `user` is an
`Authenticating.User`:

```text
-- option A
      include grade, score, status from Grading.getGrade(learner, item) otherwise none

-- option B
      include grade, score, status from Grading.getGrade(learner: learnerKey(user: learner), item) otherwise none
```

### The trade-off

Option A is the typed design: the build checks every join, and nothing needs
converting. Option B is wire-compatible with whatever text clients have ever
stored. It needs a conversion at every join, and a way to write an identity
as text, which v11 does not have (see "Not settled"). The existing data
question (legacy UUID strings) is the same for both: it is a migration, not
a concept design. My lean is A: the frontend always sends identities it got
from earlier answers, with one exception (below).

### What a client would notice

With **A**: text that is not an identity of the right kind answers `BadInput`
instead of being stored. One frontend call is affected. The grade form sends
`evidence: ""` (`frontend/src/components/lms/grade-input.tsx:51–57`), which
would have to become `null` or be left out. With **B**: nothing.

---

## 7. Task-list references: a Profiling lookup by references

**What it is for.** A task list is identified by the set of people it is for.
Commons writes that set into the list's name as sorted user ids joined by
spaces (`src/computations/task-lists.ts`). It later splits the name back into
ids, to show the members and to admit them. In Commons an id is a string, so
splitting a string gives users. In the new engine, splitting a string gives
text, and only the identity's owner can turn text into an identity. Profiling
already answers "the profiles of these users, in this order". It gets a
variant that takes **references**: ids written as text. It answers real user
identities, skipping unknown references and repeats.

### Before

`design/concepts/Profiling.md`, lines 87–89:

```text
_getProfilesOf (users: Strings) : many (user: String, displayName: String, bio: String, avatar: String)
  answers the public face of each named User that has a Profile, in the order the names are given
  answers no rows when none match
```

`src/computations/task-lists.ts`, lines 11–17:

```ts
export function taskListMembers({ key }: { key: string }): string[] {
  return key === "" ? [] : key.split(SEPARATOR);
}

export function taskListKey({ members }: { members: string[] }): string {
  return canonical(members).join(SEPARATOR);
}
```

### After

```text
-- Profiling.concept (one query)

concept Profiling [User]

queries
  profilesOfRefs(refs: seq of UserRef) : many (User, DisplayName, Bio, Avatar)
    one row per reference that names a user with a profile, in the order given;
    unknown references and repeats are skipped
```

```text
computation taskListKey(members: seq of Profiling.UserRef) : (key: TaskLists.Name)
computation taskListMembers(key: TaskLists.Name) : (members: seq of Profiling.UserRef)
```

`seq`, not `set`: the answer keeps the order of the references.

The v11 examples write the other option,
`computation taskListMembers(key: String) : (members: set of
Authenticating.User)`. That has a computation make identities out of text,
which the language does not provide. A third option avoids text altogether:
store each list's members as a set of users. Commons' task lists are
Categorizing reused, which has no such field, so that would be a new concept.

### Compositions

Before: `src/compositions/tasks/lists.ts`, lines 20–43 and 76–84:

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

After:

```text
view theTaskList(list, at) : optional (list, title, members, present, openTasks)
  detail = TaskLists.getCategoryDetail(category: list)
  title = detail.description
  members : many (user, displayName)
    each p in Profiling.profilesOfRefs(refs: taskListMembers(key: detail.name))
    include user, displayName from p
  present : many (user)
    each user in TaskListMembership.getHoldersOfRoleNamed(context: list,
                                                          name: taskListMemberRole)
  openTasks = count(each t in TaskLists.getItems(category: list)
                    where Tasking.getTask(task: t, at).state is Open)

reaction TaskListAdmitsItsMembers
  when TaskLists.ensureCategory(name: key) : (category: list)
    or TaskLists.renameCategory(name: key) : (category: list)
  where
    role = TaskListMembership.getRoleByName(name: taskListMemberRole)
    each profile in Profiling.profilesOfRefs(refs: taskListMembers(key))
  then TaskListMembership.ensureGrant(user: profile.user, context: list, role)
```

These are the v11 examples' F3 and R7, with `profilesOfRefs` in place of
`getProfilesOf`. The reaction also replaces its twin,
`ExtendedTaskListAdmitsItsMembers`. Four compositions call the lookup
(`theTaskList`, `theTaskListsOf`, and the two reactions). OpenList and
ExtendList build keys from the references the client sends, and MyLists and
GetList answer the views: 8 in all.

### What a client would notice

Nothing. Members are still sent and answered as ids, in the same order.

---

## 8. Changes the language made unnecessary

The sweeps were written against v9. Three concept changes they proposed are
not needed under v11.

**A Notifying `link` query.** The inbox shows each notification with the post
it links to. The link is an optional column, and the row must stay when it is
empty or the post is gone (`theInboxOf`, `src/compositions/forum/notifications.ts:213`).
v9 could not pass a maybe-missing value to a view, so the forum sweep proposed
`Notifying.link(notification) : optional (link)` to start the lookup from a
column that is always present. v11 settles it in the language: in a view
body, a call whose required part is missing finds nothing, and `include …
from <lookup> otherwise none` keeps the row with missing fields. So
`include post, actor from theNotificationPresentationOf(item: n.link)
otherwise none` keeps the inbox row as Commons does. This affects two
compositions (`theInboxOf`, `ReadInbox`).

**A wrong-recipient refusal.** Notifying refuses another person's notification
"as not found" (`design/concepts/Notifying.md`, line 42), with
`NOTIFICATION_NOT_FOUND`. v9 did not say whether a concept may declare the
same code the engine generates for a non-member. The forum sweep therefore
proposed renaming it (`NotRecipient`), with a handler in MarkRead and Dismiss.
v11, section 5, allows it: "A concept may also refuse a member with that same
code on purpose, to hide it." So Notifying keeps `refuses
NotificationNotFound when the notification is not the recipient's`, and
MarkRead and Dismiss stay three lines each.

**A deployment concept for configuration.** The setup-secret check and the
mail templates read the server's configuration: the public URL and the
secret's verifier (`src/deployment.ts`). The access sweep offered a read-only
Deployment concept, in case a "pure" computation could not read
configuration. v11, section 8, allows it: computations "may use fixed
configuration the application gives them at startup (a public URL, the check
of a setup secret)". So `setupSecretMatches`, `invitationMailText`/`Html`,
and `notificationMailText`/`Html` stay computations. This affects three
compositions (RegisterInitialAdmin, EmailInvitationQueuesMail,
NotificationQueuesEmail; v11 examples Q8 and R6).

---

## Not settled

1. **The forum's identity or value-typed role contexts** (section 1). This is
   the lead designer's call. Option A changes eight frontend calls and the
   admin grant form; option B changes no client but gives up typed contexts.
2. **Writing an identity as text.** Every value-key option needs it: section
   1, option B (`userKey`, `denotedUserKey`, `roleDenoted`); section 6,
   option B (`learnerKey`); and section 7 (`profilesOfRefs`). v11 has no way
   for a computation or a concept to write an identity as text, or to read
   one back, and the identity notes (`notes/ssf/08-identities.md`) promise
   that identities are opaque. Section 7 needs it whichever option is taken,
   unless task lists store their members.
3. **A parameter bound to a value type.** Section 1, option B, wants the course
   Roling with text contexts and the task-list Roling with typed ones. v11
   binds parameters only to identities.
4. **Classification values on the wire** (section 5): SSF's lowercase or
   Commons' uppercase. Either the frontend changes (73 comparisons) or the
   wire form keeps the old spelling.
5. **Classification inputs or text inputs** (section 5): `BadInput` first, or
   the concept's own code after the permission checks.
6. **Rostering's seat kind** (section 5): closed, as the v11 examples assume,
   or open, as Commons' import allows.
7. **Course records** (section 6): typed identities, as the v11 examples
   assume, or value keys, as the access sweep proposes.
8. **Task-list members** (section 7): the v11 examples' signature has a
   computation make identities out of text, which the language does not
   provide.
9. **A clock in queries** (section 2): whether `Sessioning.getUser` takes `at`
   (here) or reads the flow's instant itself (the v11 examples' V1).
10. **MoveSection** (section 3) now refuses an unknown section. I think that is
    right, but it is a behavior change.
