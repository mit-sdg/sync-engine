# The forum, commons against the new engine: results as they come

Commons is pinned to `78d7167` (the version the forum was ported from); the new forum is `rust-engine` on 2026-12-08. Results are added step by step for the lead designer's group meeting.

## 1. The backend by line count (2026-12-08)

**Counting:** code lines, without blank lines and comments, for implementation code; every line for specifications (they are prose and structure). Generated code is not counted on either side. Commons' concept code is its TypeScript (Mongo implementations, registries, errors); the new forum's is its hand-written Rust (implementations and value types).

### Totals

| Layer | Commons | New forum | Change |
|---|---:|---:|---:|
| Concept specifications (22 concepts; the port adds Hosting) | 1,906 | 1,040 | -45% |
| Concept code | 2,258 | 2,299 | +2% |
| Compositions, the 18 forum modules | 2,068 | 731 | -65% |
| Compositions, access (auth, policy, roles, session) | 505 | 118 | see note |

The access row overstates commons' side: its `policy.ts` and `auth.ts` also hold course (LMS) rules the forum does not use; the forum modules row is the clean comparison. The new forum also has its app file (`Forum.app`, 25 lines), its computations in Rust (`computing.rs`, 95), and its HTTP contract (`forum::http()`, part of `lib.rs`); commons has its assembly and HTTP policy (`application.ts` 16, `http-policy.ts` 120, `edge.ts` 85).

### By concept

| Concept | Spec, commons | Spec, new | Code, commons | Code, new |
|---|---:|---:|---:|---:|
| Authenticating | 109 | 60 | 197 | 215 |
| Bookmarking | 74 | 41 | 70 | 63 |
| Categorizing | 122 | 62 | 115 | 134 |
| Conversing | 119 | 66 | 204 | 162 |
| Flagging | 81 | 42 | 110 | 102 |
| Formatting | 54 | 27 | 55 | 110 |
| Hosting | 0 | 23 | 0 | 15 |
| Linking | 70 | 35 | 66 | 63 |
| Locking | 60 | 30 | 51 | 45 |
| Mailing | 83 | 45 | 134 | 92 |
| Notifying | 99 | 53 | 116 | 111 |
| Pinning | 86 | 49 | 90 | 104 |
| Posting | 77 | 39 | 97 | 77 |
| Profiling | 90 | 47 | 114 | 116 |
| Reacting | 84 | 46 | 93 | 120 |
| Resolving | 71 | 37 | 67 | 60 |
| Revising | 68 | 39 | 68 | 76 |
| Roling | 142 | 78 | 204 | 230 |
| Sessioning | 64 | 36 | 63 | 58 |
| Subscribing | 79 | 45 | 78 | 86 |
| Tagging | 103 | 53 | 107 | 123 |
| Tracking | 98 | 50 | 100 | 84 |
| Trashing | 73 | 37 | 59 | 53 |

### By composition module

| Module | Commons | New forum |
|---|---:|---:|
| auth (includes LMS rules) | 139 | 55 |
| bookmarks | 68 | 32 |
| categories | 117 | 42 |
| feed | 102 | 39 |
| fragments | 59 | 20 |
| hosting (new: the forum's identity) | 0 | 5 |
| links | 41 | 12 |
| moderation | 287 | 94 |
| notifications | 255 | 100 |
| pins | 109 | 31 |
| policy (includes LMS rules) | 258 | 20 |
| posts | 155 | 63 |
| profiles | 123 | 45 |
| purge | 34 | 20 |
| reactions | 60 | 23 |
| resolutions | 104 | 30 |
| revisions | 192 | 39 |
| roles | 85 | 36 |
| session | 23 | 2 |
| subscriptions | 120 | 41 |
| tags | 79 | 40 |
| threads | 118 | 44 |
| unread | 45 | 16 |

**Reading it:** the specifications are about half as long (the same purpose, principle, state, actions, and queries, without Markdown scaffolding); the concept code is about the same size in Rust as in TypeScript; the compositions are about a third the size. The side-by-side examples are in [forum-before-after.md](forum-before-after.md).

## 2. Replaying a commons pull request: #36 (2026-12-08)

**Commons PR #36, "Include the author and full message in forum
notification emails":** the notified post's author (display name, else
`@username`) and full body in both the text and HTML emails, line breaks
kept and markup escaped in HTML. Replayed on the new forum the way its
language expresses it, with the PR's tests ported.

**Kept apart, and not counted:** two things the new forum needed first.
(1) An engine change: computations whose inputs hold identities receive the
wire context, so they can spell a link (+38/−7, with a test). (2) A catch-up
to commons' *pre-PR* emails, which already named the event and discussion
and linked to the post (+353/−65, of which 151 test lines and 88 generated).
Commons features the forum does not have (administrator previews, private
audiences, assignment releases, delivery-time checks) are excluded from
commons' side line by line ([scope audit](forum-comparison-pr36-scope.md)).

| What changed (in scope) | Commons +/− (files) | New forum +/− (files) |
|---|---:|---:|
| Design notes and specifications | 22 / 6 (2) | 0 / 0 (0) |
| Concept code and registration | 2 / 0 (1) | 0 / 0 (0) |
| Compositions | 21 / 2 (1) | 13 / 3 (1) |
| Computations | 26 / 15 (1) | 52 / 5 (1) |
| **Design and implementation** | **71 / 23 (5)** | **65 / 8 (2)** |
| Generated files | 20 / 4 (1) | 38 / 32 (1) |
| Tests | 46 / 4 (2) | 86 / 8 (1) |

**Reading it:** a small PR whose work is mostly formatting text, so the
totals are close (94 lines changed against 73). The composition change is
smaller (one view that gathers the post's content and author, one line in
`where` and one in `then`), and nothing outside the composition and its
computations moved: commons also edited four design notes and its concept
registration, because there the design lives apart from the code. The
formatting itself is longer in Rust than in TypeScript (escaping HTML and
keeping paragraphs by hand). A PR that changes flows rather than text
should show the composition difference more; #59 (unread counts and
indexes) is next.
