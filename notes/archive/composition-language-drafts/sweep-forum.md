# Completeness sweep: the forum group against language v9

Scope: every composition in `~/Dev/commons/src/compositions/forum/` (18 files),
and the helpers they import from `access/session.ts`, `access/policy.ts`, and
`access/capabilities.ts`. The language is `language-v9.md`. The conventions
are those of `language-v6-examples.md`:

- queries drop the `_` prefix; error codes are UpperCamel;
- `user = activeUser (session) otherwise Unauthorized` opens every request with
  a session (the session guard's expired-session cleanup moves to a timer: the
  accepted change);
- the forum is an identity owned by a `Hosting` concept, and
  `Hosting.forum ()` replaces the string `"forum"`;
- a complement view (`notReadable`, `mayNotModerate`, `didNotAuthor`, ...) is
  dropped: `check view (...) otherwise Code` or `not` replaces it.

The old engine's rules, as read from `~/Dev/sync-engine/docs/user/reference/semantics.md`,
decide the doubtful cases: `.is.not` filters rows, so it drops the case when
the query has no row; overlapping endpoint branches both run and the first
answer wins; an uncovered case times out; a plain optional former drops its
host row, while `whether` keeps it with blank leaves; a blank input skips a
later `whether` line; a record former that finds nothing faults
(`INTERNAL_ERROR`).

Application-file bindings used below (Commons' `design/application.md`, with
the Hosting change and its concrete types replaced by owners):

```text
  Hosting
  Roling [User = Authenticating.User, Context = Hosting.Forum or Conversing.Conversation]
  Pinning [Item = Posting.Post, Scope = Hosting.Forum or Conversing.Conversation]
  Locking [Target = Posting.Post or Conversing.Conversation]          -- Commons: concrete Lockable
  Notifying [Person = Authenticating.User, Subject = Posting.Post, Link = Posting.Post]
  Mailing [Key = Notifying.Notification or Inviting.Invitation]       -- Commons: concrete MailKey
  Subscribing [Person = Authenticating.User, Target = Conversing.Conversation]
  Tracking [User = Authenticating.User, Item = Posting.Post, Scope = Conversing.Conversation]
  -- Bookmarking, Categorizing, Conversing, Flagging, Formatting, Linking, Reacting,
  -- Resolving, Revising, Tagging, Trashing: their items and targets are Posting.Post
```

Verdicts: **E** expressible in v9 as is (dropped complement views included);
**C** expressible with a concept-side change (named); **D** doubtful: it
works only under a reading v9 does not state, or with a small wire
difference; **N** not expressible. No composition in scope is N.

## 1. Every composition and its verdict

| # | Source | Composition | Kind | Verdict | Note |
| ---: | --- | --- | --- | --- | --- |
| 1 | posts.ts:21 | readable | view | E | `where exists Posting.getPost (post) and intact (item: post)` |
| 2 | posts.ts:24 | notReadable | view | E | dropped: `check readable ... otherwise NotFound` |
| 3 | posts.ts:28 | publicPostsBy | view | E | `for each post in Posting.getByAuthor (author) where intact (item: post)` |
| 4 | posts.ts:34 | thePost | former | E | v6 Q5; `optional` view; see K1 (`editedAt`) |
| 5 | posts.ts:43 | thePublicPostsOf | former | E | same body as publicPostsBy; answers `[{post}]` |
| 6 | posts.ts:47 | CreatedPostRefreshesDerivedContent | reaction | E | v6 R1 |
| 7 | posts.ts:54 | EditedPostRefreshesDerivedContent | reaction | E | as R1, on `Posting.edit (content) : (post)` |
| 8 | posts.ts:61 | DeletedPostClearsSatellites | reaction | E | v6 R9 |
| 9 | posts.ts:80 | GetPost | endpoint | E | v6 Q5 (exception X3) |
| 10 | posts.ts:94 | PostsByAuthor | endpoint | E | `answer (posts: thePublicPostsOf (author))` |
| 11 | posts.ts:99 | EditPost | endpoint | E | code in §2.3; exception X1 |
| 12 | posts.ts:120 | DeletePost | endpoint | E | v6 Q9 (exception X1) |
| 13 | threads.ts:18 | intact | view | E | |
| 14 | threads.ts:21 | readableConversation | view | E | code in §2.3 |
| 15 | threads.ts:31 | publicTarget | view | E | union input; two helper views (K3), §2.3 |
| 16 | threads.ts:36 | theThread | former | E | K1 (`parent`), K4 (`post`); §2.3 |
| 17 | threads.ts:59 | placementOf | view | E | `optional (conversation)` |
| 18 | threads.ts:70 | TrackRootUnread | reaction | E | |
| 19 | threads.ts:76 | TrackReplyUnread | reaction | E | v6 R2 |
| 20 | threads.ts:82 | CreateThread | endpoint | E | v6 Q3 |
| 21 | threads.ts:92 | ReplyToThread | endpoint | E | v6 Q4 |
| 22 | threads.ts:119 | ForItem | endpoint | E | `answer (conversation: placementOf (item))`: null if none |
| 23 | fragments.ts:8 | theProfileFaceOf | former | E | `optional`, from `Profiling.getProfileFields` |
| 24 | fragments.ts:18 | thePrivateProfileOf | former | E | same, with `email` |
| 25 | fragments.ts:30 | thePostSummaryOf | former | E | v6 F2; K1 (`editedAt`) |
| 26 | fragments.ts:41 | publicThreadPosts | view | E | v6 F2 |
| 27 | fragments.ts:52 | theThreadStatsOf | former | E | v6 F2 (total view) |
| 28 | feed.ts:10 | theHomeFeedByActivity | former | E | v6 F2 |
| 29 | feed.ts:45 | theHomeFeedByCreation | former | E | as F2 over `Conversing.getConversations ()` |
| 30 | feed.ts:73 | theThreadContext | former | E | `: many` (0 or 1 row); §2.3 |
| 31 | feed.ts:97 | GetThread | endpoint | E | `answer (thread: theThread (conversation), context: theThreadContext (conversation))` |
| 32 | feed.ts:106 | ListLatest | endpoint | E | |
| 33 | feed.ts:110 | ListActivity | endpoint | E | |
| 34 | purge.ts:7 | PurgeClearsCoreForumState | reaction | E | v6 R8 |
| 35 | moderation.ts:12 | theTrashBin | former | E | |
| 36 | moderation.ts:21 | theLockedList | former | E | via publicTarget |
| 37 | moderation.ts:28 | theOpenFlags | former | D | field `count` (D-names), §2.1 |
| 38 | moderation.ts:35 | theFlagsOn | former | E | |
| 39 | moderation.ts:47 | theModerationQueue | former | D | field `count` (D-names); chained `whether` needs a helper view (K6); §2.1 |
| 40 | moderation.ts:95 | TrashItem | endpoint | E | v6 Q2 |
| 41 | moderation.ts:119 | RestoreItem | endpoint | E | `ItemNotTrashed` let through |
| 42 | moderation.ts:131 | PurgeItem | endpoint | E | sets off the purge reactions |
| 43 | moderation.ts:143 | TrashList | endpoint | E | non-moderator: `NotFound` |
| 44 | moderation.ts:154 | IsTrashed | endpoint | E | `answer (trashed: Trashing.isTrashed (item))` |
| 45 | moderation.ts:169 | GetTrashedPost | endpoint | E | §2.3; exception X3 |
| 46 | moderation.ts:200 | LockTarget | endpoint | E | via publicTarget; `target: Locking.Target` |
| 47 | moderation.ts:220 | UnlockTarget | endpoint | E | via publicTarget; `TargetNotLocked` let through |
| 48 | moderation.ts:235 | LockList | endpoint | E | |
| 49 | moderation.ts:239 | IsLocked | endpoint | E | via publicTarget |
| 50 | moderation.ts:250 | FlagRaise | endpoint | E | |
| 51 | moderation.ts:262 | FlagResolve | endpoint | E | `outcome` stays `String`, so `ValidationFailed` still answers (§3) |
| 52 | moderation.ts:284 | FlagsOpen | endpoint | D | answers theOpenFlags (D-names) |
| 53 | moderation.ts:295 | FlagsForTarget | endpoint | E | |
| 54 | notifications.ts:28 | PurgeClearsNotifications | reaction | E | |
| 55 | notifications.ts:32 | NotificationQueuesEmail | reaction | E | `when` + `on MailRecipientInvalid: ignore` for exact parity (K7); §2.3 |
| 56 | notifications.ts:52 | isNotMentionedIn | view | E | inlined: `where not Posting.isMentioned (...)` (v6 R4) |
| 57 | notifications.ts:60 | isNotYetNotifiedAbout | view | E | inlined: `where not Notifying.hasFor (...)` (v6 R5) |
| 58 | notifications.ts:65 | otherUsersMentionedIn | view | E | v6 V3 |
| 59 | notifications.ts:75 | ReplyNotifiesParentAuthor | reaction | E | §2.3 |
| 60 | notifications.ts:94 | ReplyNotifiesWatchers | reaction | E | v6 R4 |
| 61 | notifications.ts:116 | RootMentionsNotify | reaction | E | `when Conversing.start (item, at)` / `for each mentioned in otherUsersMentionedIn (post: item)` |
| 62 | notifications.ts:130 | ReplyMentionsNotify | reaction | E | §2.3 |
| 63 | notifications.ts:148 | EditMentionsNotify | reaction | E | v6 R5 |
| 64 | notifications.ts:165 | AcceptNotifiesAnswerAuthor | reaction | E | §2.3 |
| 65 | notifications.ts:183 | theNotificationsOf | former | E | K1 (`link`) |
| 66 | notifications.ts:199 | theNotificationPresentationOf | former | E | nested one-row objects via named views (K4); §2.2 |
| 67 | notifications.ts:213 | theInboxOf | former | C | a call on an optional column must keep the row: new `Notifying.link` query, or language change L1; §2.2 |
| 68 | notifications.ts:229 | ListNotifications | endpoint | E | |
| 69 | notifications.ts:235 | ReadInbox | endpoint | C | answers theInboxOf |
| 70 | notifications.ts:241 | UnreadCount | endpoint | E | rename it (`unreadNotificationCount`, `at "/notifications/unreadCount"`): one namespace; `answer (count: ...)` |
| 71 | notifications.ts:250 | MarkRead | endpoint | D | wrong-recipient refusal shares the generated `NotificationNotFound` (D-refusal); §2.1 |
| 72 | notifications.ts:261 | MarkAllRead | endpoint | E | |
| 73 | notifications.ts:268 | Dismiss | endpoint | D | as MarkRead |
| 74 | revisions.ts:11 | theRevisionHistoryOf | former | E | |
| 75 | revisions.ts:23 | theRevisionNumberedOf | former | E | `: many` over an optional query, 0 or 1 row (K2); §2.3 |
| 76 | revisions.ts:33 | theLatestRevisionOf | former | E | as 75 |
| 77 | revisions.ts:44 | RecordRevisionOnCreate | reaction | E | |
| 78 | revisions.ts:50 | RecordRevisionOnEdit | reaction | E | |
| 79 | revisions.ts:55 | PurgeClearsRevisions | reaction | E | |
| 80 | revisions.ts:59 | ListRevisions | endpoint | E | `check readable (post: item) otherwise NotFound` |
| 81 | revisions.ts:76 | GetRevision | endpoint | E | as 80 |
| 82 | revisions.ts:93 | LatestRevision | endpoint | E | as 80 |
| 83 | revisions.ts:110 | ModeratorListRevisions | endpoint | E | §2.3 |
| 84 | revisions.ts:142 | ModeratorGetRevision | endpoint | E | as 83 |
| 85 | revisions.ts:174 | ModeratorLatestRevision | endpoint | E | as 83 |
| 86 | resolutions.ts:11 | theResolutionOf | former | D | field `answer` (D-names); 0 or 1 row (K2) |
| 87 | resolutions.ts:23 | PurgedPostClearsResolutions | reaction | E | v6 R10 |
| 88 | resolutions.ts:36 | AcceptAnswer | endpoint | D | input `answer` vs the `answer` step (D-names); §2.1 |
| 89 | resolutions.ts:66 | ClearResolution | endpoint | E | readable, then `authored`, then `Resolving.clear` |
| 90 | resolutions.ts:91 | GetResolution | endpoint | D | answers theResolutionOf (D-names) |
| 91 | resolutions.ts:102 | IsResolved | endpoint | E | |
| 92 | categories.ts:11 | theCategories | former | E | |
| 93 | categories.ts:22 | theItemsIn | former | E | |
| 94 | categories.ts:28 | theCategoryOf | former | E | 0 or 1 row (K2) |
| 95 | categories.ts:38 | PurgeUnassignsCategory | reaction | E | `where exists Categorizing.getCategory (item)` |
| 96 | categories.ts:44 | CreateCategory | endpoint | E | `check mayAdminister (user) otherwise Forbidden` |
| 97 | categories.ts:58 | DeleteCategory | endpoint | E | generated `CategoryNotFound` = old `CATEGORY_NOT_FOUND` |
| 98 | categories.ts:72 | AssignCategory | endpoint | E | same for `category` |
| 99 | categories.ts:93 | UnassignCategory | endpoint | E | |
| 100 | categories.ts:114 | ListCategories | endpoint | E | |
| 101 | categories.ts:118 | CategoryItems | endpoint | E | |
| 102 | categories.ts:122 | CategoryForItem | endpoint | E | |
| 103 | profiles.ts:12 | theProfileOf | view | E | |
| 104 | profiles.ts:16 | theUserSearch | former | E | plain `profile` drops users with no profile, as in v9's view body |
| 105 | profiles.ts:24 | theUserPage | former | C | Hosting (roles in the forum); chained `whether` needs a helper view (K6); §2.3 |
| 106 | profiles.ts:46 | GetProfile | endpoint | D | two answer shapes (D-shape); overlapping branches (X2); §2.1 |
| 107 | profiles.ts:82 | SetDisplayName | endpoint | E | v6 Q1 |
| 108 | profiles.ts:92 | SetBio | endpoint | E | |
| 109 | profiles.ts:102 | SetAvatar | endpoint | E | |
| 110 | profiles.ts:111 | SearchUsers | endpoint | E | `check isActiveCourseMember (user) otherwise NotFound` |
| 111 | profiles.ts:128 | ResolvePublicUser | endpoint | E | §2.3 |
| 112 | subscriptions.ts:20 | theSubscriptionsOf | former | E | |
| 113 | subscriptions.ts:32 | theSubscribersOf | former | E | |
| 114 | subscriptions.ts:39 | theWatchedThreadsOf | former | E | two `for each` lines; §2.3 |
| 115 | subscriptions.ts:59 | PurgeClearsConversationSubscriptions | reaction | E | v6 R11 |
| 116 | subscriptions.ts:69 | Subscribe | endpoint | E | |
| 117 | subscriptions.ts:87 | Unsubscribe | endpoint | E | |
| 118 | subscriptions.ts:101 | MySubscriptions | endpoint | E | |
| 119 | subscriptions.ts:107 | IsSubscribed | endpoint | E | |
| 120 | subscriptions.ts:124 | Subscribers | endpoint | E | |
| 121 | tags.ts:10 | theTags | former | E | |
| 122 | tags.ts:15 | theTagsOn | former | E | |
| 123 | tags.ts:22 | theTargetsTagged | former | E | |
| 124 | tags.ts:29 | theTargetsTaggedWithName | former | E | `tag = Tagging.getByName (name)` then `for each target in Tagging.getTargets (tag)` |
| 125 | tags.ts:37 | PurgeClearsTags | reaction | E | |
| 126 | tags.ts:41 | CreateTag | endpoint | E | `check exists activeUser (session) otherwise Unauthorized` |
| 127 | tags.ts:51 | AddTag | endpoint | E | generated `TagNotFound` = old `TAG_NOT_FOUND` |
| 128 | tags.ts:63 | RemoveTag | endpoint | E | needs `on TagNotFound: fail TagNotApplied` (K5); §2.3 |
| 129 | tags.ts:75 | TagTargets | endpoint | E | |
| 130 | tags.ts:79 | TagTargetsByName | endpoint | E | |
| 131 | tags.ts:83 | TagsForTarget | endpoint | E | |
| 132 | tags.ts:94 | ListTags | endpoint | E | |
| 133 | pins.ts:11 | thePinsOf | former | C | `scope: Pinning.Scope` includes `Hosting.Forum` |
| 134 | pins.ts:17 | PurgeClearsPins | reaction | E | |
| 135 | pins.ts:21 | PinItem | endpoint | C | Hosting; the forum scope is sent as the forum's identity, not `"forum"`; §2.2 |
| 136 | pins.ts:48 | UnpinItem | endpoint | C | as PinItem |
| 137 | pins.ts:74 | SetPinPriority | endpoint | C | as PinItem |
| 138 | pins.ts:100 | PinsForScope | endpoint | C | as PinItem |
| 139 | pins.ts:105 | IsPinned | endpoint | C | as PinItem |
| 140 | bookmarks.ts:10 | readableBookmarksOf | view | E | |
| 141 | bookmarks.ts:17 | theBookmarksOf | former | E | |
| 142 | bookmarks.ts:22 | theBookmarkedPostsOf | former | E | `post = thePostSummaryOf (item)` (plain drops, as the original) |
| 143 | bookmarks.ts:32 | PurgeClearsBookmarks | reaction | E | |
| 144 | bookmarks.ts:36 | SaveBookmark | endpoint | E | |
| 145 | bookmarks.ts:48 | UnsaveBookmark | endpoint | E | |
| 146 | bookmarks.ts:60 | ListBookmarks | endpoint | E | |
| 147 | bookmarks.ts:66 | IsSaved | endpoint | E | |
| 148 | reactions.ts:10 | theReactionsOn | former | E | `user = r.reactor` renames |
| 149 | reactions.ts:21 | theReactionCountsOn | former | D | field `count` (D-names) |
| 150 | reactions.ts:27 | PurgeClearsReactions | reaction | E | |
| 151 | reactions.ts:31 | AddReaction | endpoint | E | |
| 152 | reactions.ts:46 | RemoveReaction | endpoint | E | `answer (ok: true)` |
| 153 | reactions.ts:60 | ReactionsForTarget | endpoint | E | |
| 154 | links.ts:9 | theBacklinksOf | former | E | |
| 155 | links.ts:16 | theForwardLinksOf | former | E | |
| 156 | links.ts:22 | Backlinks | endpoint | E | |
| 157 | links.ts:36 | Forward | endpoint | E | |
| 158 | unread.ts:9 | theUnreadOf | former | E | |
| 159 | unread.ts:13 | UnreadList | endpoint | E | |
| 160 | unread.ts:22 | UnreadCount | endpoint | E | `answer (count: Tracking.getUnreadCount (user, scope))` |
| 161 | unread.ts:34 | MarkSeen | endpoint | E | `item` is a parameter: kind check only |
| 162 | unread.ts:44 | MarkAllSeen | endpoint | E | `answer (user)` |
| 163 | access/session.ts:7 | activeUser | view (helper) | E | v6 V1 |
| 164 | access/session.ts:11 | InvalidSessionIsRejected | session guard (helper) | accepted | each request's `otherwise Unauthorized`; expired sessions end on a timer |
| 165 | access/capabilities.ts:1 | FORUM | constant (helper) | C | becomes `Hosting.forum ()` |
| 166 | access/policy.ts:7 | mayModerate | view (helper) | C | v6 V2 (Hosting) |
| 167 | access/policy.ts:18 | mayNotModerate | view (helper) | E | dropped |
| 168 | access/policy.ts:25 | mayAdminister | view (helper) | C | as mayModerate, with `"administer"` |
| 169 | access/policy.ts:36 | mayNotAdminister | view (helper) | E | dropped |
| 170 | access/policy.ts:45 | mayManageRoster | view (helper) | C | Hosting |
| 171 | access/policy.ts:55 | mayNotManageRoster | view (helper) | E | dropped |
| 172 | access/policy.ts:214 | mayPinInScope | view (helper) | C | Hosting; scope is a union; §2.2 |
| 173 | access/policy.ts:222 | mayNotPinInScope | view (helper) | E | dropped |
| 174 | access/policy.ts:236 | isActiveCourseMember | view (helper) | E | `where Rostering.getSeatByUser (user).status = "ACTIVE"` |
| 175 | access/policy.ts:248 | authored | view (helper) | E | `where Posting.getPost (post).author = user` |
| 176 | access/policy.ts:252 | didNotAuthor | view (helper) | E | dropped |
| 177 | access/policy.ts:258 | mayEditPost | view (helper) | E | inlined into EditPost's checks |
| 178 | access/policy.ts:270 | mayNotEditPost | view (helper) | E | dropped |

## 2. Doubtful and hard cases in full

No case in scope is NOT expressible. §2.1 has the doubtful cases (D), §2.2
the cases that need a concept-side change and point to a language change
(C), and §2.3 the v9 code for the other non-trivial cases (E). Each case
gives the source, why it is hard, the closest v9, and a proposed minimal
language change where one would help.

### 2.1 Doubtful (D)

#### D-names. Wire names that are also v9 words: `count` and `answer`

Six compositions: theOpenFlags, theModerationQueue, theReactionCountsOn,
FlagsOpen (field `count`); AcceptAnswer and theResolutionOf (input or field
`answer`), and GetResolution through theResolutionOf.

```ts
// moderation.ts:28
export const theOpenFlags = former("the open flags ()", (_inputs, { target, count }) =>
  each(Flagging._getOpenTargets({}).is({ target, count }))
    .where(readable({ post: target }))
    .form({ target, count }),
);
// resolutions.ts:36
export const AcceptAnswer = endpoint(
  "/resolutions/accept",
  ({ session, question, answer, user, at, resolution }) =>
    receive({ session, question, answer }).then(
```

**Why.** A view must bind every field its header names (§7), so
`: many (target, count)` binds a variable `count`, which is also the built-in
`count (list)` (§3). A request input named `answer` is a variable in a body
whose ending step is `answer (...)`. v9 does not say whether built-in names
and step words are reserved. The wire names (`count`, `answer`) are part of
the API, so renaming them would change the answers. Uses that are only a field
label (`answer (count: Tracking.getUnreadCount (user, scope))`) or a part label
(`Resolving.getQuestionsAnswered (answer: item)`) bind no variable, so I count
them as E.

**Closest v9** (correct if these names are not reserved):

```text
view theOpenFlags () : many (target, count)
  for each o in Flagging.getOpenTargets ()
  where readable (post: o.target)
  include target, count from o                 -- binds `count`, also a built-in

request acceptAnswer (session, question, answer) at "/resolutions/accept"
  user = activeUser (session) otherwise Unauthorized
  check readable (post: question) otherwise NotFound
  check readable (post: answer) otherwise NotFound
  check authored (user, post: question) otherwise Forbidden
  resolution = Resolving.accept (question, answer, by: user, at: now)
  answer (resolution)                          -- the step, next to the input `answer`

view theResolutionOf (question) : many (answer, resolvedBy, resolvedAt)
  r = Resolving.getResolution (question)
  where readable (post: r.answer)
  include answer, resolvedBy, resolvedAt from r
```

AcceptAnswer's order matches the original's branches: an unreadable question,
then an unreadable answer (`hidden-answer` needs a readable question), give
`NotFound`; only when both are readable does a non-author get `Forbidden`.

**Proposed change (L2).** State that built-in names and step words are
contextual: `count`, `sum`, `min`, `max`, `distinct`, and `first` are built-ins
only in call position over a list, and `answer`, `fail`, `check`, and `commit`
are step words only at the start of a step. Anywhere else, any lowerCamel name
may name an input, field, column, or part. Whatever the rule, write it down,
because wire names come from concepts and clients.

#### D-shape. GetProfile answers two different shapes

```ts
// profiles.ts:46-78 (abridged)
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

**Why.** `profile` is `{displayName, bio, avatar, email}` for oneself and for
staff, and `{displayName, bio, avatar}` for other members. v9 §5 says "All
answers of one request have one type", so the member path must answer an
`email` field too (as `null`). The JSON gains `"email": null` where it had no
key. The frontend reads `me?.profile.email ?? ""`
(`frontend/src/app/settings/page.tsx:68`), so it behaves the same, but the
generated client type changes from a union to `email: string | null`.

There is a second difference (X2). A reader viewing their own profile, with no
active seat and without `roster:manage`, matches both `success` and `hidden`,
and the original answers whichever runs first. v9 must pick one; I pick the
private profile.

**Closest v9:**

```text
request getProfile (session, user) at "/profiles/get"
  reader = activeUser (session) otherwise Unauthorized
  if reader = user or mayManageRoster (user: reader)
    check exists Profiling.getProfile (user) otherwise NotFound
    answer (profile: thePrivateProfileOf (user))
  check isActiveCourseMember (user: reader) otherwise NotFound
  check exists Profiling.getProfile (user) otherwise NotFound
  answer (profile: theProfileShownToMembers (user))

view theProfileShownToMembers (user) : optional (displayName, bio, avatar, email)
  f = Profiling.getProfileFields (user)
  include displayName, bio, avatar from f
  email = none                                 -- the one wire difference
```

Every error answer matches: each failing case of the original answers
`NOT_FOUND`.

**Proposed change (L3), either:**

- (a) accept it: a missing field answers `null`, and the generated type marks
  it nullable. No language change; record the difference.
- (b) let a request's answers take different shapes when each answer is a
  named view's shape, with the generated type being their union.

I recommend (a): it keeps v8's one-type rule, and no client tells the two
apart.

#### D-refusal. MarkRead and Dismiss: a member refused "as not found"

```ts
// notifications.ts:250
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

Notifying.md:42: "another person's notification is refused as not found", with
`refuse NOTIFICATION_NOT_FOUND`.

**Why.** Under v9 an unknown notification is refused at the call with the
generated `NotificationNotFound`, which is the old code. Another person's
notification is a member, so the concept itself refuses it, and its spec
names that refusal `NOTIFICATION_NOT_FOUND` too. v9 says "Concepts do not
declare their own 'not found' refusals for their own identities"; it does not
say whether a concept may declare, for a member, a refusal with the same name
as the generated one.

**Closest v9.** If sharing the name is allowed, the request is three lines,
as in Commons:

```text
request markRead (session, notification) at "/notifications/markRead"
  user = activeUser (session) otherwise Unauthorized
  marked = Notifying.markRead (notification, recipient: user)
  answer (notification: marked)
```

If it is not allowed, Notifying renames its refusal (say `NotRecipient`), and
the request hides it:

```text
  marked = Notifying.markRead (notification, recipient: user)
    on NotRecipient: fail NotificationNotFound
```

**Proposed change (L4).** One sentence in §5: "A concept may refuse a member
with its set's generated `<Type>NotFound` code (to hide it); both refusals then
share the code." The alternative is the concept change in §3.

### 2.2 Concept-side cases that point to a language change (C)

#### theInboxOf and ReadInbox: a call on an optional column, keeping the row

```ts
// notifications.ts:213
export const theInboxOf = former(
  "the inbox of (user)",
  ({ user }, { notification, kind, link, createdAt, read }) =>
    each(
      Notifying._getInbox({ recipient: user }).is({ notification, kind, link, createdAt, read }),
    )
      .form({ notification, kind, link, createdAt, read })
      .splicing(whether(theNotificationPresentationOf({ item: link }))),
);
// notifications.ts:199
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
```

**Why.** `link` is an optional column (`_getInbox ... link: Link|Null`;
Notifying.md:36, "an optional link"). The original keeps every inbox row and
fills `post` and `actor` with nulls when `link` is blank or its post is gone.
In v9:

- `theNotificationPresentationOf (item: n.link)` is not allowed, because a
  maybe-missing value cannot be an argument (§3);
- binding `link = n.link` first leaves the case out, which drops the row;
- a nested `: many` field keeps the row but changes the wire shape (a list
  instead of spliced fields);
- views have no `if let`.

So v9 has no form for "call this when the value is present, otherwise
missing" inside a view. A blank `link` cannot happen in Commons today (every
`notify` passes `link: item`), but a post whose author deleted it (DeletePost
does not clear notifications) can, and that case is covered below.

**Closest v9, with a concept-side change.** Add a query to Notifying,
`link (notification) : optional (link)`, so the chain starts from a column that
is always present:

```text
view theInboxOf (user) : many (notification, kind, link, createdAt, read, post, actor)
  for each n in Notifying.getInbox (recipient: user)
  include notification, kind, createdAt, read from n
  link = n.link otherwise none                                  -- K1
  include post, actor from notificationPresentation (notification: n.notification)

view notificationPresentation (notification) : optional (post, actor)
  item = Notifying.link (notification)                          -- new query
  post = thePostSummaryOf (item)
  actor = theActorOf (user: post.author)

view theActorOf (user) : optional (user, username, displayName, avatar)
  username = Authenticating.getById (user).username
  f = Profiling.getProfileFields (user) otherwise none
  include displayName, avatar from f
```

`include ... from` an optional view call gives missing fields, so the row is
kept with `post` and `actor` null. That is the original's `whether` splice.
The nested objects `post` and `actor` need named views (K4).

Parity note (X4): for a notification whose post was deleted, the original
splices a *record* former (one promised) that finds nothing. The engine docs
do not say whether `whether` keeps the row (null leaves) or the promise check
faults (`INTERNAL_ERROR`). v9 answers nulls.

**Proposed change (L1), which removes the need for the new query and for
K6's helper views.** "In a head or a view body, a call with a maybe-missing
argument is a lookup that finds nothing when that argument is missing." Then:

```text
  include post, actor from theNotificationPresentationOf (item: n.link)
```

This is exactly the old engine's blank-input rule for `whether`. It also
shortens theModerationQueue and theUserPage:

```text
  node = Conversing.getNodeByItem (item: target) otherwise none
  conversation = Conversing.getConversation (node) otherwise none
```

#### The pins: the forum scope as an identity

```ts
// policy.ts:214
export const mayPinInScope = view(
  "(user) may pin in (scope)",
  ({ user, scope }, _outputs, _bindings) => [
    where(Roling._hasCapability({ user, context: scope, capability: "pin" }).is({ allowed: true })),
    where(Roling._hasCapability({ user, context: FORUM, capability: "pin" }).is({ allowed: true })),
  ],
).holds();
```

`scope` is a conversation, or `"forum"` for a forum-wide pin
(`tests/app/trust-floor.test.ts:401-403` pins with `scope: "forum"`; the
frontend sends only conversations, `thread-view.tsx:72`). Commons binds
`Pinning.Scope is Conversing.Conversation`, but its values are strings, so
`"forum"` passes.

**Why.** In v9 an identity input is checked for kind when the request is
decoded, so `"forum"` is not a valid `Pinning.Scope`. With Hosting (v6), the
scope is `Hosting.Forum or Conversing.Conversation`, and the client sends the
forum's identity. That is a client-visible change to the input, and the client
needs a way to learn the identity.

**Closest v9:**

```text
view mayPinIn (user, scope)
  where Roling.hasCapability (user, context: scope, capability: "pin")
     or Roling.hasCapability (user, context: Hosting.forum (), capability: "pin")

request pinItem (session, item, scope, priority) at "/pins/pin"
  user = activeUser (session) otherwise Unauthorized
  check mayPinIn (user, scope) otherwise Forbidden
  check readable (post: item) otherwise NotFound
  pin = Pinning.pin (item, scope, priority, at: now)
  answer (pin)

request theForum () at "/forum"                     -- new: how a client learns the identity
  answer (forum: Hosting.forum ())
```

UnpinItem, SetPinPriority, PinsForScope, IsPinned, and thePinsOf follow the
same pattern. **Language change:** none (this is the agreed Hosting
convention). Record the wire change: `scope: "forum"` becomes the forum's
identity.

### 2.3 v9 code for the other non-trivial cases (E)

**EditPost** (posts.ts:99; branches use `mayEditPost` / `mayNotEditPost`,
policy.ts:258-284):

```text
request editPost (session, post, content) at "/posts/edit"
  user = activeUser (session) otherwise Unauthorized
  existing = Posting.getPost (post) otherwise PostNotFound
  check intact (item: post) otherwise NotFound
  check existing.author = user otherwise Forbidden
  conversation = conversationOf (item: post) otherwise NotFound   -- original: no answer (X1)
  check not Locking.isLocked (target: conversation) otherwise Forbidden
  Posting.edit (post, content, at: now)
  answer (post)

view conversationOf (item) : optional (conversation)
  node = Conversing.getNodeByItem (item)
  conversation = Conversing.getConversation (node)
```

The answers match the original's disjoint branches: a missing post gives
`PostNotFound`; a trashed one `NotFound` (`mayNotEditPost` needs it untrashed);
another author's `Forbidden`; a locked conversation `Forbidden`. X1: a post
with no node matched no branch, so the original timed out.

**readableConversation and publicTarget** (threads.ts:21, 31):

```text
view readableConversation (conversation)
  for each t in Conversing.getThread (conversation)
  where no Conversing.parentOf (node: t.node)
  where exists Posting.getPost (post: t.item) and intact (item: t.item)

view publicTarget (target: Locking.Target)
  where publicPostTarget (target) or publicConversationTarget (target)

view publicPostTarget (target: Locking.Target)
  where target is Posting.Post
  where readable (post: target)

view publicConversationTarget (target: Locking.Target)
  where target is Conversing.Conversation
  where readableConversation (conversation: target)
```

K3: the one-line form `where (target is Posting.Post and readable (post: target)) or ...`
relies on `is` narrowing inside `and`. v9 states left-to-right narrowing only
for missing values, so I use separate `where` lines, the form §4 shows.

**theThread** (threads.ts:36):

```text
view theThread (conversation) : many (node, item, parent, depth, post, rendered)
  for each t in Conversing.getThread (conversation)
  where intact (item: t.item)
  include node, item, depth from t
  parent = t.parent otherwise none                -- K1: the root's parent is missing
  post = thePostSummaryOf (item)                  -- K4: the nested object
  rendered = Formatting.getRendered (target: item)
```

**theThreadContext** (feed.ts:73), a list of 0 or 1 row as in the original
(`each`):

```text
view theThreadContext (conversation) : many (item, category, tags, locked, acceptedAnswer,
                                             replyCount, lastActivityAt, participants)
  for each t in Conversing.getThread (conversation)
  where no Conversing.parentOf (node: t.node)
  item = t.item
  where intact (item)
  category = Categorizing.getHome (item) otherwise none
  tags = Tagging.getTags (target: item)
  locked = Locking.isLocked (target: conversation)
  acceptedAnswer = Resolving.getResolution (question: item).answer otherwise none
  include replyCount, lastActivityAt, participants from theThreadStatsOf (conversation)
```

**theModerationQueue** (moderation.ts:47), D for `count` only:

```text
view theModerationQueue () : many (target, count, conversation, post, rendered, flags)
  for each o in Flagging.getOpenTargets ()
  include target, count from o
  post = thePostSummaryOf (item: target)
  rendered = Formatting.getRendered (target)
  conversation = conversationOf (item: target) otherwise none    -- K6
  flags : many (flag, reporter, reason, createdAt)
    for each f in Flagging.getFlags (target)
    where f.status = "open"
    include flag, reporter, reason, createdAt from f
```

K6: the original chains `whether(_getNodeByItem)` into
`whether(_getConversation({ node }))`. v9 cannot pass the maybe-missing `node`,
so a helper view does the chain (`conversationOf`, above). L1 would remove the
helper.

**theUserPage** (profiles.ts:24):

```text
view theUserPage (user) : (profile, roles, posts)
  profile = theProfileFaceOf (user) otherwise none
  roles : many (role, name)
    for each role in Roling.getRoles (user, context: Hosting.forum ())
    name = Roling.getRoleDetail (role).name
  posts : many (item, conversation, post)
    for each item in Posting.getByAuthor (author: user)
    where intact (item)
    conversation = conversationOf (item) otherwise none           -- K6
    post = thePostSummaryOf (item) otherwise none
```

**theWatchedThreadsOf** (subscriptions.ts:39):

```text
view theWatchedThreadsOf (user) : many (conversation, subscribedAt, post,
                                        replyCount, lastActivityAt, participants)
  for each s in Subscribing.getSubscriptions (user)
  conversation = s.target
  where readableConversation (conversation)
  for each t in Conversing.getThread (conversation)
  where no Conversing.parentOf (node: t.node)
  subscribedAt = s.subscribedAt
  post = thePostSummaryOf (item: t.item) otherwise none
  include replyCount, lastActivityAt, participants from theThreadStatsOf (conversation)
```

**theRevisionNumberedOf** (revisions.ts:23); theLatestRevisionOf and
theCategoryOf are the same. The original's `each(...)` over an `optional`
query answers a list of 0 or 1:

```text
view theRevisionNumberedOf (number, item) : many (content, savedAt)
  r = Revising.getRevision (item, number)
  include content, savedAt from r
```

K2: v9 does not say outright that a `: many` view may have no `for each`; its
rules allow it (the body yields one case or none).

**ModeratorListRevisions** (revisions.ts:110):

```text
request moderatorListRevisions (session, item) at "/moderation/revisions/list"
  user = activeUser (session) otherwise Unauthorized
  check mayModerate (user) otherwise NotFound
  check exists Posting.getPost (post: item) otherwise NotFound
  check Trashing.isTrashed (item) otherwise NotFound
  answer (revisions: theRevisionHistoryOf (item))
```

**GetTrashedPost** (moderation.ts:169) is the same, ending
`found = thePost (post: item) otherwise NotFound` / `answer (post: found)`.

**NotificationQueuesEmail** (notifications.ts:32):

```text
reaction NotificationQueuesEmail
  when Notifying.notify (recipient, at) : (notification)
  email = Authenticating.getById (user: recipient).email
  then
    Mailing.enqueue (key: notification, recipient: email,
                     subject: "New Commons notification",
                     text: notificationMailText (notification),
                     html: notificationMailHtml (notification), at)
      on MailRecipientInvalid: ignore
```

K7: in the old engine, a refusal in a reaction never changed the request's
answer. In v9 an unhandled one is a fault that rolls the request back. So for
exact parity, the one reachable refusal here is ignored. v6's `after` form is
the alternative; it moves the mail to its own flow.

**ReplyNotifiesParentAuthor, ReplyMentionsNotify, AcceptNotifiesAnswerAuthor**
(notifications.ts:75, 130, 165). `.is.not` drops the case when the post is
missing, which is what binding in the head does:

```text
reaction ReplyNotifiesParentAuthor
  when Conversing.reply (item, parent, at)
  parentItem = Conversing.getItem (node: parent)
  parentAuthor = Posting.getPost (post: parentItem).author
  replyAuthor = Posting.getPost (post: item).author
  where replyAuthor != parentAuthor
  then Notifying.notify (recipient: parentAuthor, kind: "reply", subject: item, link: item, at)

reaction ReplyMentionsNotify
  when Conversing.reply (item, parent, at)
  parentItem = Conversing.getItem (node: parent)
  parentAuthor = Posting.getPost (post: parentItem).author
  for each mentioned in otherUsersMentionedIn (post: item)
  where mentioned != parentAuthor
  then Notifying.notify (recipient: mentioned, kind: "mention", subject: item, link: item, at)

reaction AcceptNotifiesAnswerAuthor
  when Resolving.accept (answer, by, at)
  answerAuthor = Posting.getPost (post: answer).author
  where answerAuthor != by
  then Notifying.notify (recipient: answerAuthor, kind: "accepted", subject: answer,
                         link: answer, at)
```

**RemoveTag** (tags.ts:63). Tagging.md:58-65 refuses only `TAG_NOT_APPLIED`
here, so an unknown tag answered `TAG_NOT_APPLIED`. v9's call-boundary check
would answer the generated `TagNotFound` instead (K5):

```text
request removeTag (session, target, tag) at "/tags/remove"
  check exists activeUser (session) otherwise Unauthorized
  check readable (post: target) otherwise NotFound
  untagged = Tagging.removeTag (target, tag)
    on TagNotFound: fail TagNotApplied
  answer (target: untagged)
```

**ResolvePublicUser** (profiles.ts:128). `_resolveIdentity` is `one` with
nullable columns:

```text
request resolvePublicUser (ref) at "/users/resolve"
  found = Authenticating.resolveIdentity (ref)
  answer (user: found.user, username: found.username)
```

### 2.4 Clarifications the forum needs (no verdict changes)

- **K1. `include` of an optional column.** By §3, an optional column is a
  lookup, and a lookup bound in a view body leaves the case out. If `include`
  binds that way, then `include ... editedAt from p` (thePost,
  thePostSummaryOf, the v6 F2 code) drops every post that was never edited,
  and `include ... parent` drops each thread's root. I wrote
  `x = row.col otherwise none` for these. Either state that `include` never
  leaves a case out (a missing column is a missing field), or require the
  explicit form. The first matches v6's examples.
- **K2. A `: many` view with no `for each`** yields 0 or 1 row (four
  formers). State it.
- **K3. `is` narrowing inside one condition** (`target is T and f (target)`).
  State that `is`, like `exists`, narrows left to right in `and` and `or`.
  Helper views work without it.
- **K4. Nested one-row objects** (`post: form({...})`, `actor: form({...})`)
  have no inline syntax: each needs a named view (thePostSummaryOf,
  theActorOf). A nested `post : (author, content, createdAt, editedAt)` field,
  like the nested `: many` field, would remove four small views. This is
  optional.
- **K5. The generated `<Type>NotFound` replaces a concept's different code**
  where the concept answered a non-member with something else (RemoveTag). An
  `on` handler restores it; the flow tree should show this.
- **K6. Chained `whether`** (node → conversation) needs a helper view; see L1.
- **K7. Refusals in reactions.** The original never let a reaction refusal
  change a request's answer; v9 faults. Every reaction in scope rules its
  refusals out by its head or an `if`, except NotificationQueuesEmail's
  `MailRecipientInvalid`, which is handled above.
- **One request namespace:** two endpoints are both named `UnreadCount`
  (notifications.ts:241, unread.ts:22); one is renamed, and its path stays
  with `at`.

**Parity exceptions** (where the original had no defined answer; v9 must
give one):

- **X1.** EditPost and DeletePost for a post with no conversation node: the
  original timed out; v9 answers `NotFound`.
- **X2.** GetProfile, reading your own profile with no active seat and no
  roster capability: the original answered whichever branch ran first; v9
  answers the profile.
- **X3.** GetPost and GetTrashedPost for a post with no rendering: the
  original record former faulted (`INTERNAL_ERROR`); v9 answers `NotFound`.
  This is unreachable, because R1 always renders.
- **X4.** theInboxOf row for a notification whose post was deleted: the
  original either faulted or answered nulls (unclear); v9 answers nulls.

## 3. Concept-side changes needed

1. **Hosting** (new, as in v6): `ensureForum ()`, `forum () : (Forum)`, with
   `when started then Hosting.ensureForum ()`. It replaces the `FORUM`
   constant in mayModerate, mayAdminister, mayManageRoster, mayPinInScope, and
   theUserPage. Its bindings are `Roling [Context = Hosting.Forum or Conversing.Conversation]`
   and `Pinning [Scope = Hosting.Forum or Conversing.Conversation]`.
   Client-visible: the pin requests take the forum's identity instead of
   `"forum"`, and a new request (`/forum`) exposes it.
2. **Notifying gets `link (notification) : optional (link)`** for theInboxOf
   and ReadInbox. It is unnecessary if L1 is adopted.
3. **Notifying's wrong-recipient refusal**: rename it (say `NotRecipient`),
   with `on NotRecipient: fail NotificationNotFound` in MarkRead and Dismiss.
   It is unnecessary if L4 is adopted.
4. **Specs drop their non-member "not found" refusals**, which v9 generates:
   `Posting.edit` and `Posting.delete` (`POST_NOT_FOUND`), `Conversing.reply`
   (`PARENT_NODE_NOT_FOUND`; ReplyToThread answers it itself, v6 Q4),
   `Conversing.remove` (`NODE_NOT_FOUND`), `Categorizing.assign`,
   `deleteCategory`, and `renameCategory` (`CATEGORY_NOT_FOUND`),
   `Tagging.addTag` and `deleteTag` (`TAG_NOT_FOUND`), and the non-member half
   of `Notifying.markRead` and `dismiss`. Every generated code has the old
   code's name, except where K5 applies.
5. **Sessioning takes a token** (v6 M3), and expired sessions end on a timer
   (accepted).
6. **Do not change:** Flagging's `resolve (outcome: String)`. A classification
   value would answer `BadInput` at decode where Commons answers
   `VALIDATION_FAILED`. Flagging's status `"open"` and Rostering's `"ACTIVE"`
   may become classification values (`Open`, `Active`) or stay strings;
   neither changes an answer.
7. **Application-file bindings** (not concept changes): `Locking.Target` and
   `Mailing.Key` become unions of owners instead of Commons' concrete
   `Lockable` and `MailKey`.

## 4. Counts

178 compositions: the 162 in the 18 forum files, plus 16 helpers (14 policy
and session views, the session guard, and the `FORUM` constant).

| Kind | Total | E | C | D | N | Accepted change |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Endpoints | 83 | 71 | 6 | 6 | 0 | 0 |
| Reactions | 24 | 24 | 0 | 0 | 0 | 0 |
| Views | 13 | 13 | 0 | 0 | 0 | 0 |
| Formers | 42 | 35 | 3 | 4 | 0 | 0 |
| Helpers (views, guard, constant) | 16 | 10 | 5 | 0 | 0 | 1 |
| **Total** | **178** | **153** | **14** | **10** | **0** | **1** |

- **E (153)** includes 9 complement views that are dropped or inlined:
  notReadable, isNotMentionedIn, isNotYetNotifiedAbout, mayNotModerate,
  mayNotAdminister, mayNotManageRoster, mayNotPinInScope, didNotAuthor,
  mayNotEditPost.
- **C (14):** Hosting (FORUM, mayModerate, mayAdminister, mayManageRoster,
  mayPinInScope, theUserPage, thePinsOf, and 5 pin endpoints); the Notifying
  query (theInboxOf, ReadInbox).
- **D (10):** D-names (theOpenFlags, theModerationQueue, theReactionCountsOn,
  FlagsOpen, theResolutionOf, GetResolution, AcceptAnswer); D-shape
  (GetProfile); D-refusal (MarkRead, Dismiss).
- **N:** none.
- **Proposed language changes:** L1 (a maybe-missing argument makes a call a
  lookup), L2 (contextual built-ins and step words), L3 (state the answer-shape
  rule; I recommend accepting `null`), L4 (a member may be refused with the
  generated not-found code).
- **Clarifications:** K1–K7.
- **Parity exceptions:** X1–X4, all on inputs where the original answer was
  undefined or not reachable.
