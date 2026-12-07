# Answer key (one point per question; half a point for partly right)

Item 1, TrashItem
- a. Forbidden (the permission check comes before the existence check).
- b. NotFound.
- c. The item is trashed, recorded as trashed by that moderator at the current time; the request answers the item.

Item 2, DeletePost
- a. PostHasReplies.
- b. Forbidden.
- c. NotFound (a trashed post is treated as not found).

Item 3, AcceptInvitation
- a. The verify step fails with its refusal (InvitationInvalid in this app); nothing else happens.
- b. InvitationInvalid (the same answer as a wrong password; v11 states it; in TypeScript, "verify's error" counts).
- c. A new account (username, password, the invitation's email address), a profile (display name, email), and the invitation is claimed by the new user; the request answers the new user.

Item 4, ReplyNotifiesWatchers
- a. Every subscriber of the conversation, except the reply's author, the author of the post being replied to, and anyone mentioned in the reply (and subscribers without an account).
- b. No.
- c. No.

Item 5, PurgeClearsCoreForumState
- a. It is deleted (and its formatting, links, backlinks, flags, and tracking are cleared; an item lock is lifted).
- b. It is unlocked.
- c. It is removed, if it has no replies (children).

Item 6, theGradebook
- a. The grade items, and the active students sorted by roster name, each with user, roster name, email, section, and one cell per grade item with grade, score, and status.
- b. The cell is present, with grade, score, and status empty (null).
- c. No; only active students.
