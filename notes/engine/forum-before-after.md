# Forum backend before and after

## In short

- **Same behavior where it was measured.** Commons' eight forum wire
  fixtures (411 steps) run against the generated forum; 398 match exactly,
  12 wait on one generator change (named one-column rows on the wire), and
  one is a bug in commons' own fixture.
- **Much less to write and read.** The compositions are 1,027 lines against
  commons' 2,666 (61% fewer). Concept specifications are 1,040 lines against
  1,906. Hand-written concept code is about the same (2,649 against 2,534).
- **More checked for you.** Membership and kind checks, missing values,
  atomic flows, and the flow tree come from the language and the build; the
  order analysis caught a real ordering bug in commons' purge.
- **The costs.** About 30,000 lines of generated Rust (no one writes or
  reads it day to day, but it is compiled); a few explicit conversions
  between concepts' value types; some commons conveniences (aliases, string
  contexts) left out or moved to the edge.

## 1. What was compared

The Rust port keeps the 96 Commons forum and access request addresses and adds `/forum`. Commons is pinned to `78d7167`. The port is pinned to `30e3aaf`, the fixture replay commit.

The comparison covers threads, posts, moderation, feeds, notifications, and the related forum features. It includes sign-in, sessions, roles, and the policy rules the forum calls. It leaves out course and task workflows, invitations, and mail delivery.

The replay matched **398 of 411 steps** across eight Commons fixtures. The steps include 370 requests, 23 setup calls, and 18 direct concept calls. The harness normalizes identities, time placeholders, and error names. Twelve steps expose the same wire-shape difference. The generated Rust emits bare identities where Commons sends named one-column view rows. The generator change is in progress. One Commons fixture sends `user` to a query that reads `reactor` and records an empty list. The replay passes Mara as the reactor and finds her two reactions. `example-apps/forum/tests/wire_replay/mod.rs` · `notes/compositions/02-language.md` section 3.

## 2. Size

These are physical lines, including blank lines and comments. Counts use the pinned files. The generated Rust count uses one forum build’s formatted `OUT_DIR` output.

| Layer | Commons | Rust port | Counting boundary |
| --- | ---: | ---: | --- |
| Compositions | 2,666 lines, 23 files or file slices | 1,027 lines, 23 files | Commons includes all 18 `src/compositions/forum/*.ts` modules and five access files or slices described below. The port includes `app/compositions/*.composition`. App assembly, computation implementations, and the flow tree are outside this row. Computation declarations in composition files count. |
| Concept specifications | 1,906 lines, 22 files | 1,040 lines, 23 files | The full `design/concepts/<Name>.md` files in Commons and `app/concepts/*.concept` files in the port. The port adds Hosting. Composition design notes and generated read-back are outside this row. |
| Handwritten concept code | 2,534 lines, 65 files | 2,649 lines, 45 files | All `.ts` files in the 22 Commons concept directories, including registries, errors, and helpers. All `.rs` files in the port’s 23 concept directories under `src/`, including value types and rendering helpers. Shared assembly, app computations, and engine code are outside this row. |
| Concept tests | 2,220 lines, 22 files | 3,944 lines, 24 files | Commons’ corresponding `tests/concepts/*.test.ts` files. The port’s `tests/concepts/*.rs` files and their `tests/concepts.rs` driver. Both counts leave out fixture replay, app integration tests, and shared test infrastructure outside those files. |
| Generated code and types | 2,256 lines in one file | 30,345 lines, 24 files | Commons’ `generated/wire.ts` blocks for the 96 in-scope endpoints in `CommonsWire` and `CommonsWireHttp`. Those blocks account for 1,165 and 1,091 lines respectively. Shared type helpers, other routes, and generated documentation are outside the count. The port includes `app.rs` (20,798 lines) and 23 generated concept interfaces (9,547 lines). It leaves out the flow tree, shared engine, and build tooling. |

The Commons access count includes `roles.ts` and `session.ts` in full. In `auth.ts` it leaves out `AcceptInvitation`. In `capabilities.ts` it counts the forum and bootstrap constants through `INITIAL_ROSTER_BOOTSTRAP_CAPABILITIES`. In `policy.ts` it counts the preamble and thirteen definitions. These are the positive and negative moderation, administration, roster-management, pinning, and edit rules, plus `isActiveCourseMember`, `authored`, and `didNotAuthor`. The roster checks count because profile endpoints use them.

The authored composition layer has 1,639 fewer lines, about 61%. Handwritten concept code grew by 115 lines. The generated row compares different work. Commons emits compile-time endpoint types. The port also generates executable state access, action guards, codecs, and dispatch.

## 3. Side by side

Each block shows the selected declarations in full. Other helpers remain in their source files.

### Edit a post

**Commons** · `src/compositions/forum/posts.ts`

```ts
export const EditPost = endpoint(
  "/posts/edit",
  ({ session, post, content, user, at }) =>
    receive({ session, post, content }).then(
      where(activeUser({ session }), no(Posting._getPost({ post })))
        .then(respond({ error: "POST_NOT_FOUND" }))
        .named("missing-post"),
      where(now(at), activeUser({ session }).is({ user }), mayEditPost({ user, post }))
        .then(Posting.edit({ post, content, at }))
        .then(respond({ post }))
        .named("post"),
      where(activeUser({ session }), Trashing._isTrashed({ item: post }).is({ trashed: true }))
        .then(respond({ error: "NOT_FOUND" }))
        .named("trashed-post"),
      where(activeUser({ session }).is({ user }), mayNotEditPost({ user, post }))
        .then(respond({ error: "FORBIDDEN" }))
        .named("post-forbidden"),
    ),
  { input: { required: ["session", "post", "content"] } },
);
```

**Port** · `app/compositions/posts.composition`

```text
request editPost(session, post, content) at "/posts/edit"
  user = activeUser(session) otherwise Unauthorized
  existing = Posting.getPost(post) otherwise PostNotFound
  check intact(post) otherwise NotFound
  check existing.author is user otherwise Forbidden
  conversation = conversationOf(post) otherwise NotFound
  check not Locking.isLocked(conversation) otherwise Forbidden
  Posting.edit(post, content, at: now)
  answer (post)
```

- Commons uses separate branches and policy views to select a response. The port puts the session, existence, trash, author, and lock checks in one sequence.
- The sequence makes the error precedence visible. A valid session and live, author-owned post with missing placement now get an explicit `NotFound`.

### Purge a post and clean up its state

**Commons** · `src/compositions/forum/purge.ts` and `src/compositions/forum/posts.ts`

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

**Port** · `app/compositions/purge.composition` and `app/compositions/posts.composition`

```text
view rootConversationOf(item) : optional (conversation)
  node = Conversing.getNodeByItem(item)
  no Conversing.parentOf(node)
  conversation = Conversing.getConversation(node)

reaction PurgeClearsCoreForumState
  when Trashing.purge(item)
  then
    if conversation = rootConversationOf(item) where Locking.isLocked(conversation)
      Locking.unlock(conversation)
    if Locking.isLocked(item)
      Locking.unlock(item)
    Formatting.clear(item)
    Linking.clearLinks(item)
    Linking.clearBacklinks(item)
    Flagging.clearTarget(item)
    Tracking.unregister(item)
    if exists Posting.getPost(item)
      Posting.delete(item)
    else if node = Conversing.getNodeByItem(item) where not Conversing.hasChildren(node)
      Conversing.remove(node)

reaction DeletedPostClearsSatellites
  when Posting.delete(post)
  then
    Formatting.clear(post)
    Reacting.clearTarget(post)
    Pinning.clearItem(post)
    Bookmarking.clearItem(post)
    Tagging.clearTarget(post)
    Tracking.unregister(post)
    Linking.clearLinks(post)
    Linking.clearBacklinks(post)
    if node = Conversing.getNodeByItem(post) where not Conversing.hasChildren(node)
      Conversing.remove(node)
```

- Both versions share the ordinary deletion cleanup. The port matches `Posting.delete`’s input to carry the post key into cleanup after deletion.
- The port looks up and clears the conversation lock before deletion can remove the root node. The earlier order triggered a warning in the port.
- The flow tree exposes overlap between the two cleanup paths. For example, both can clear formatting and links. That overlap remains visible in review.

### Notify the parent author and mentioned users

**Commons** · `src/compositions/forum/notifications.ts`

```ts
export const ReplyNotifiesParentAuthor = reaction(
  ({ item, parent, parentItem, parentAuthor, at }) =>
    when(Conversing.reply({ item, parent, at }).responds({}))
      .where(
        Conversing._getItem({ node: parent }).is({ item: parentItem }),
        Posting._getPost({ post: parentItem }).is({ author: parentAuthor }),
        Posting._getPost({ post: item }).is.not({ author: parentAuthor }),
      )
      .then(
        Notifying.notify({
          recipient: parentAuthor,
          kind: "reply",
          subject: item,
          link: item,
          at,
        }),
      ),
);

export const ReplyMentionsNotify = reaction(({ item, parent, mentioned, parentItem, at }) =>
  when(Conversing.reply({ item, parent, at }).responds({}))
    .where(
      otherUsersMentionedIn({ post: item }).is({ user: mentioned }),
      Conversing._getItem({ node: parent }).is({ item: parentItem }),
      Posting._getPost({ post: parentItem }).is.not({ author: mentioned }),
    )
    .then(
      Notifying.notify({
        recipient: mentioned,
        kind: "mention",
        subject: item,
        link: item,
        at,
      }),
    ),
);
```

**Port** · `app/compositions/notifications.composition`

```text
reaction ReplyNotifiesParentAuthor
  when Conversing.reply(item, parent, at)
  where
    parentItem = Conversing.getItem(parent)
    parentAuthor = Posting.getPost(parentItem).author
    replyAuthor = Posting.getPost(item).author
    replyAuthor is not parentAuthor
  then Notifying.notify(recipient: parentAuthor, kind: "reply", subject: item, link: item, at)

reaction ReplyMentionsNotify
  when Conversing.reply(item, parent, at)
  where
    parentItem = Conversing.getItem(parent)
    parentAuthor = Posting.getPost(parentItem).author
    each mentioned in otherUsersMentionedIn(item)
    mentioned is not parentAuthor
  then Notifying.notify(recipient: mentioned, kind: "mention", subject: item, link: item, at)
```

- Both versions exclude self-notifications. When the authors differ, the parent author gets the reply notification and is excluded from the mention rule.
- The port names the parent item and authors as lookups. Its `each` shows which matching users get an action. A missing parent or post leaves no matching case.
- Watcher notifications remain a separate reaction on the same reply.

### Build the notification inbox

**Commons** · `src/compositions/forum/notifications.ts`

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

export const theInboxOf = former(
  "the inbox of (user)",
  ({ user }, { notification, kind, link, createdAt, read }) =>
    each(
      Notifying._getInbox({ recipient: user }).is({
        notification,
        kind,
        link,
        createdAt,
        read,
      }),
    )
      .form({ notification, kind, link, createdAt, read })
      .splicing(whether(theNotificationPresentationOf({ item: link }))),
);
```

**Port** · `app/compositions/notifications.composition`

```text
view theNotificationPresentationOf(item) : optional (post, actor)
  post = thePostSummaryOf(item)
  username = Authenticating.getById(post.author).username
  actor : (user, username, optional displayName, optional avatar)
    user = post.author
    include displayName, avatar from Profiling.getProfileFields(user) otherwise none

view theInboxOf(user) : many (notification, kind, optional link, createdAt, read, optional post, optional actor)
  each entry in Notifying.getInbox(recipient: user)
  include notification, kind, link, createdAt, read from entry
  include post, actor from theNotificationPresentationOf(entry.link) otherwise none
```

- Commons uses `whether` and `splicing` to keep inbox rows when enrichment is absent. The port names the optional fields in the view and keeps them with `otherwise none`.
- A missing link or linked post leaves the notification in the inbox. Its post and actor presentation are null. A missing profile can leave the actor’s display fields null while the account name remains.

### Remove a tag and preserve the refusal

**Commons** · `src/compositions/forum/tags.ts`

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

**Port** · `app/compositions/tags.composition`

```text
request removeTag(session, target, tag) at "/tags/remove"
  check exists activeUser(session) otherwise Unauthorized
  check readable(target) otherwise NotFound
  Tagging.removeTag(target, tag)
    on TagNotFound: fail TagNotApplied
  answer (target)
```

- Both require a live session and a readable post. Commons’ Tagging implementation checks whether the tag was applied to that target.
- The port’s generated member guard can refuse an absent tag before the concept runs. The local handler maps `TagNotFound` to `TagNotApplied` to preserve the endpoint’s refusal for that case.

## 4. What the language and engine now do for you

| Mechanism | Forum example and consequence |
| --- | --- |
| Kind and membership checks | The registry checks that a decoded identity has an allowed origin. An action checks membership for identities from its own concept. For example, `Tagging.addTag` gets a generated `TagNotFound` guard. A Tagging target belongs to Posting, so the request still checks `readable(target)` itself. |
| Missing values | A missing one-row lookup in a request has an explicit outcome such as `otherwise PostNotFound`. An optional query can instead yield no value, and a many-row query can yield an empty list. A rule can drop a case on a missing lookup. The inbox declares where it keeps nulls. The checker requires a presence guard for negation or ordering comparisons that would otherwise treat absence as evidence. |
| Atomic flows | A request and its immediate reactions share one flow. If tracking or derived content faults during thread creation, the request rolls back its writes. A handled refusal rolls back that action to its savepoint. `commit error` explicitly keeps the flow’s writes. An after-commit reaction runs in a separate flow. |
| Flow tree | `Forum.flow` shows the paths `purgeItem` can take, the concepts each action writes, and the errors and faults it can produce. It also lists duplicate call paths and client identities that reach foreign-concept actions without a membership check. A snapshot test checks the tree. |
| Order warnings | The initial purge order read Conversing after `Posting.delete` could trigger `Conversing.remove`. For a reply-less root, that can erase the link to its conversation before the unlock lookup. Moving the unlock first keeps that lookup valid. Immediate sibling reactions select their cases before running their actions. |
| Returned-member checks | A concept’s own identity output must refer to a member when the call returns. `Roling.revoke` used to return a grant it had just deleted. The replay faulted at `Roling.revoke.grant`. The fixed request reads the grant before revoking it and can still answer with that key. |

## 5. Concept changes the port made

| Change | Reason |
| --- | --- |
| Hosting owns a typed forum identity and establishes it at startup. | Roles and pins can target either the forum or a conversation. The forum-wide context is an identity with a known origin. |
| True/false answers use `Boolean`. | A result such as `Locking.isLocked` can serve directly as a condition. |
| Removing a member no longer returns that member from its owning action. | Returned-member checks now enforce the output contract. Removal reactions can match inputs. For API replies that still carry the old key, `getGrant`, `getBookmark`, `getSubscription`, and `pinFor` let requests find it before removal. |
| Linking takes typed targets through `setLinks`. | The app’s `linkedPosts` computation decodes link text with the app’s wire context. The composition filters for current posts before passing the targets to Linking. `userReference` and `roleReference` decode textual references at the app boundary for the same reason. |
| Flagging stores the classification `Open`, `Upheld`, or `Dismissed`. | The state has three allowed stages. The outcome input remains text so invalid input can still receive `ValidationFailed`. |
| Sessioning uses a credential token and flow time. | The app can apply the one-day lifetime at the same flow time across calls. The runtime supplies secure entropy for the token. |
| Concepts share Rust value types for names used across the app. | The generated calls agree on the representation. For example, Posting, Linking, and Revising use the same `Content` type. |

## 6. Behavior differences from Commons

- **Failure boundaries.** Commons can keep earlier concept writes if a later step fails. In the port, the request and its immediate reactions commit or roll back together. This changes failure behavior beyond the successful paths in the fixtures.
- **Profiles and search.** There is no Rostering state in the forum port. A caller can read their own profile, and a caller with roster-management capability can read another user’s private profile. The course-member profile branch is absent. A signed-in search returns `NotFound`.
- **Role and scope aliases.** The port accepts a role ID or exact role name for `/roles/revoke`. `/roles/grant` still takes a role ID. Role endpoints that accept a user require a typed user ID. Commons’ user-name aliases and arbitrary string contexts remain outside that contract. The replay maps `"forum"` to the Hosting identity for role and pin scopes.
- **Wire values.** The in-process registry uses origin-qualified identity strings and integer times. Commons uses UUID strings and JSON date strings. Flag status spelling and error codes also differ at that boundary. The fixture adapter accounts for those representations. The twelve named-row mismatches described above remain at the pinned commit.
- **Link text.** Commons stores strings extracted from post content. The port keeps decoded links to posts that exist when the links are set. A new post with a future target key does not establish a link until its content is processed again.
- **Expired sessions and missing data.** An expired token reads as absent. Session checks reject it without the synchronous deletion done by Commons’ session guard. The port gives explicit errors for missing placement on edit or delete and for a post whose rendering cannot be loaded.
- **Mail.** The port records notification mail in a queue. Delivery by a mail worker is outside this comparison.

## 7. Not compared yet

Performance, persistence, and the frontend. The replay uses an in-memory generated app and a deterministic fixture harness.
