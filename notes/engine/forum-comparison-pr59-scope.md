# Commons PR #59 scope

Counts use raw unified diffs as in the PR #36 comparison. Generated files and tests have their own rows.

| Excluded Commons file | Added | Removed | Scope |
| --- | ---: | ---: | --- |
| src/concepts/assigning/assigning.mongo.ts | 15 | 0 | Assignment releases by assignee and by assignment plus assignee |
| src/concepts/rostering/rostering.mongo.ts | 19 | 0 | Course seats by user and status |
| src/concepts/tasking/tasking.mongo.ts | 11 | 0 | Tasks by scope and by assignee |
| **Course total** | **45** | **0** | |

The notification composition and generated wire changes share forum and course types on some lines. Those lines also carry the forum change and count once. The added forum audience tests verify subject/link admission. The Rust regression test uses a trashed post to exercise that invariant under the port's public-forum policy. The shared Mongo index helper and its tests serve all four forum concepts and count in full.

The backend table follows the PR #36 categories. Commons' frontend patch is 18 additions and 12 removals in one file. The Rust repository's demo consumes the Commons frontend from a separate checkout.

| Category | Commons + / − (files) | Rust + / − (files) |
| --- | ---: | ---: |
| Design notes and specifications | 5 / 1 (2) | 6 / 0 (1) |
| Concept code and registration | 101 / 6 (5) | 31 / 0 (1) |
| Compositions | 22 / 12 (1) | 18 / 4 (2) |
| Computations | 0 / 0 (0) | 0 / 0 (0) |
| Design and implementation | 128 / 19 (8) | 55 / 4 (4) |
| Generated files | 30 / 18 (2) | 23 / 14 (1) |
| Tests | 154 / 2 (5) | 180 / 0 (2) |
