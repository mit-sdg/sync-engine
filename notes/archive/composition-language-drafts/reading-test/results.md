# Reading and writing tests of the composition language (v11)

Run on 2026-12-07 with fresh agents through Paseo, read-only, outside the
repository, given only the material in their prompt.

## Reading test

**Method.** Six commons compositions: TrashItem (1), DeletePost (2),
AcceptInvitation (3), ReplyNotifiesWatchers (4), PurgeClearsCoreForumState
(5), theGradebook (6). Each reader saw every item once, half in the earlier
TypeScript notation and half in v11 (group A: 1, 3, 5 in v11; group B: 2, 4,
6 in v11), with a short primer on concepts and no explanation of either
notation. Three behaviour questions per item, scored against `key.md`, and a
clarity rating from 1 to 5. Readers: Haiku 5.5 and Sonnet 5.5, one of each
per group.

| Reader | v11 correct | TypeScript correct | v11 clarity | TypeScript clarity |
| --- | ---: | ---: | ---: | ---: |
| Haiku, A | 9 / 9 | 8 / 9 | 4.3 | 3.7 |
| Haiku, B | 9 / 9 | 9 / 9 | 3.7 | 3.3 |
| Sonnet, A | 9 / 9 | 8 / 9 | 4.0 | 3.7 |
| Sonnet, B | 9 / 9 | 9 / 9 | 4.0 | 4.0 |
| **All** | **36 / 36** | **34 / 36** | **4.0** | **3.7** |

- Both TypeScript misses are the same: in the gradebook, two readers took
  `whether(…)` to drop an ungraded cell; it keeps the cell with empty fields.
  Both v11 readers of the gradebook read `otherwise none` correctly.
- On AcceptInvitation, v11 readers could name the answer for an unknown
  invitation (`InvitationInvalid`, from the visible handler); TypeScript
  readers could only say "whatever `verify` refuses with".
- v11 items were rated as clear or clearer on every item; never less clear.
- What v11 readers still had to guess: what a helper view means when its
  definition is not shown (`isIntact`), which codes an action refuses with
  (not visible at the call), and whether `otherwise none` keeps a row.

**Caveats.** Four readers and six items: comprehension is near the ceiling
for these models, so the difference is small and the clarity ratings carry
most of the signal. Human students would be a stronger test.

## Writing test

**Method.** Two fresh agents (Haiku 5.5, Sonnet 5.5) got the v11 draft, a
sheet of concept signatures, and two tasks: a request (edit your own review,
with `NotSignedIn`, `ReviewNotFound`, `Forbidden`) and a reaction (when a
post is archived, unpin its pinned reviews and notify each reviewer).

**Result.** Both wrote the request identically and correctly. Both wrote
the reaction as two reactions (one per job), correctly in structure; Sonnet's
was fully correct; Haiku passed a review row where a review identity was
expected (`Reviewing.isPinned(review)` with `review` bound to a row of
`reviews(item)`), which the type checker would catch.

**What they found unclear** (answered in v11 by clarifications):

- whether a one-column true/false query works as a bare condition line;
- how a several-column query's columns are named on a row
  (`(Review, Reviewer, Rating)` gives `review`, `reviewer`, `rating`);
- whether one reaction may do two independent per-row jobs;
- how to answer a whole row from a query.
