# Forum backend before and after

## 1. What was compared

The source excerpts and physical line counts compare Commons at `78d7167`
with the Rust forum at `624368f`. That Rust revision exposes 96 Commons
forum and access request addresses and adds `/forum`. The measured scope
covers threads, posts, moderation, feeds, notifications, sign-in, sessions,
and roles. Course and task workflows, invitations, and mail delivery are
outside the comparison.

At the pinned revision, **410 of 411 steps** match across eight Commons
fixtures after the harness normalizes identities, time placeholders, and
error names. The total includes 370 requests, 23 setup calls, and 18 direct
concept calls. The unmatched fixture sends `user` to a Commons query that
reads `reactor`. Commons records an empty list. Passing Mara as the reactor
finds her two reactions. The [forum note](forum-port.md#fixture-replay)
describes the fixture suite in this repository.

## 2. Size

These are physical lines, including blank lines and comments. Counts use the pinned files. The generated Rust count uses one forum build’s formatted `OUT_DIR` output.

| Layer | Commons | Rust port | Counting boundary |
| --- | ---: | ---: | --- |
| Compositions | 2,666 lines, 23 files or file slices | 1,027 lines, 23 files | Commons includes all 18 `src/compositions/forum/*.ts` modules and five access files or slices described below. The port includes `app/compositions/*.composition`. App assembly, computation implementations, and the flow tree are outside this row. Computation declarations in composition files count. |
| Concept specifications | 1,906 lines, 22 files | 1,040 lines, 23 files | The full `design/concepts/<Name>.md` files in Commons and `app/concepts/*.concept` files in the port. The port adds Hosting. Composition design notes and generated read-back are outside this row. |
| Handwritten concept code | 2,534 lines, 65 files | 2,649 lines, 45 files | All `.ts` files in the 22 Commons concept directories, including registries, errors, and helpers. All `.rs` files in the port’s 23 concept directories under `src/`, including value types and rendering helpers. Shared assembly, app computations, and engine code are outside this row. |
| Concept tests | 2,220 lines, 22 files | 3,944 lines, 24 files | Commons’ corresponding `tests/concepts/*.test.ts` files. The port’s `tests/concepts/*.rs` files and their `tests/concepts.rs` driver. Both counts leave out fixture replay, app integration tests, and shared test infrastructure outside those files. |
| Generated code and types | 2,256 lines in one file | 24,200 lines, 24 files | Commons’ `generated/wire.ts` blocks for the 96 in-scope endpoints in `CommonsWire` and `CommonsWireHttp`. Those blocks account for 1,165 and 1,091 lines respectively. Shared type helpers, other routes, and generated documentation are outside the count. The port includes `app.rs` (16,266 lines) and 23 generated concept interfaces (7,934 lines). It leaves out the flow tree, shared engine, and build tooling. |

The Commons access count includes `roles.ts` and `session.ts` in full. In `auth.ts` it leaves out `AcceptInvitation`. In `capabilities.ts` it counts the forum and bootstrap constants through `INITIAL_ROSTER_BOOTSTRAP_CAPABILITIES`. In `policy.ts` it counts the preamble and thirteen definitions. These are the positive and negative moderation, administration, roster-management, pinning, and edit rules, plus `isActiveCourseMember`, `authored`, and `didNotAuthor`. The roster checks count because profile endpoints use them.

The authored composition layer has 1,639 fewer lines, about 61%. Handwritten concept code grew by 115 lines. The generated row compares different work. Commons emits compile-time endpoint types. The port also generates executable state access, action guards, codecs, and dispatch.

## 3. Side by side

The declarations below use the spellings of the pinned revisions.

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
- A valid session and live, author-owned post with missing placement get an explicit `NotFound`. The sequence sets which error wins when several checks could fail.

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
- The port looks up and clears the conversation lock before deletion can remove the root node the lookup needs.
- Both cleanup paths can clear formatting and links. The flow tree exposes these repeated calls.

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
- At the pinned revision, a missing link or linked post leaves the notification in the inbox with null presentation. The forum applies a visibility check before enrichment. It keeps a notification with an absent link when its subject is readable. A distinct unreadable link excludes the row. See [the inbox view](../../example-apps/forum/app/compositions/notifications.composition).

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

## 4. Checks in the language and engine

| Mechanism | Forum example |
| --- | --- |
| Identity kinds and membership | The registry checks a wire identity's origin. A generated guard for `Tagging.addTag` requires the tag to be a member. The target belongs to Posting, so the request checks `readable(target)`. |
| Missing values | A missing request lookup can name an outcome such as `otherwise PostNotFound`. An optional query can yield no row. A rule can drop its case on a missing lookup. The checker requires presence for negation or comparisons that would otherwise treat absence as evidence. |
| Transactions | A request and its immediate reactions share a flow. A fault during derived content or tracking rolls back the thread creation. A handled refusal rolls the action back to its savepoint. A `commit error` keeps the writes if they pass commit checks. An `after` reaction runs in a separate flow. |
| Flow tree | The generated flow tree describes paths, writes, errors, and faults. It also shows duplicate call paths and client identities that reach foreign-concept actions without a membership check. |
| Reaction order | Immediate sibling reactions select their cases before they run their actions. In purge cleanup, the conversation lookup precedes deletion so the lookup can still find the root node. |
| Returned members | A concept's own identity output must name a member when the call returns. The revoke request looks up the grant before calling `Roling.revoke`, then answers with the saved key. |

## 5. Concept design in the Rust forum

| Design | Reason |
| --- | --- |
| Hosting owns a typed forum identity and establishes it at startup. | Roles and pins can target either the forum or a conversation. |
| True and false answers use `Boolean`. | An answer such as `Locking.isLocked` can serve directly as a condition. |
| Reactions on deletion can match the call's input. | The input carries the member's identity through cleanup after deletion. |
| Linking takes typed targets through `setLinks`. | The app decodes link text with the wire context and retains targets that are members of Posting. |
| Flagging uses the stages `Open`, `Upheld`, and `Dismissed`. | The `uphold` and `dismiss` actions choose the outcome and move every open flag on the target. |
| Sessioning hashes credentials and checks expiration against the current time. | The session identity can be used by the timer without passing the credential to it. |
| The app shares Rust value types by name. | Posting and Revising agree on the representation of `Content`. |

## 6. Behavior differences from Commons

- **Failure boundaries.** The Rust engine runs a request and its immediate
  reactions in one transaction. Commons can keep earlier writes if a later
  step fails.
- **Profiles and search.** The Rust forum lets users read their own private
  profile and uses roster-management capability for access to another user's
  private profile. Search requires a session and searches display names.
- **Role and scope aliases.** The Rust `/roles/revoke` accepts a role ID or
  name, and `/roles/grant` takes a role ID. Role endpoints take typed user
  IDs and typed forum or conversation contexts. The fixture adapter maps
  `"forum"` to the Hosting identity.
- **Wire values.** The Rust registry uses origin-qualified identities and
  integer times. The Commons fixtures use UUID strings and date strings.
  The harness accounts for representation differences.
- **Link text.** Commons records strings extracted from post content. The
  Rust app keeps links to posts that exist when it processes the content.
- **Expired sessions.** A Rust session check treats an expired token as
  absent. Timing runs the action that removes expired sessions.
- **Mail.** The Rust app queues rendered mail and a driver delivers it.
  The example file provider writes deliveries to disk.

The line counts and code excerpts cover the pinned backend sources. See the
[HTTP benchmarks](forum-comparison.md#4-performance) for performance.
