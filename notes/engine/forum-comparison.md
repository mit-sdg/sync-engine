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
