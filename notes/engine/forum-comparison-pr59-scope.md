# Commons PR #59 scope

The [PR #59 patch](https://github.com/mit-sdg/commons/pull/59/files) at
`22700b6` and the Rust replay `37bd48b9..83205127` supply the counts for the
[feature comparison](forum-comparison.md). Counts use raw unified diffs.
Generated files and tests have their own rows.

| Excluded Commons file | Added | Removed | Scope |
| --- | ---: | ---: | --- |
| src/concepts/assigning/assigning.mongo.ts | 15 | 0 | Assignment releases by assignee and by assignment plus assignee |
| src/concepts/rostering/rostering.mongo.ts | 19 | 0 | Course seats by user and status |
| src/concepts/tasking/tasking.mongo.ts | 11 | 0 | Tasks by scope and by assignee |
| **Course total** | **45** | **0** | |

The notification composition and generated wire changes share forum and course types on some lines. Those lines also carry the forum change and count once. The forum audience tests check admission by subject and link. The Rust regression test uses a trashed post to exercise that invariant under the port's public-forum policy. The shared Mongo index helper and its tests serve all four forum concepts and count in full.

The Commons browser polling patch is outside the backend count. It adds 18
lines and removes 12 in one file.

| Category | Commons + / − (files) | Rust + / − (files) |
| --- | ---: | ---: |
| Design notes and specifications | 5 / 1 (2) | 6 / 0 (1) |
| Concept code and registration | 101 / 6 (5) | 31 / 0 (1) |
| Compositions | 22 / 12 (1) | 18 / 4 (2) |
| Computations | 0 / 0 (0) | 0 / 0 (0) |
| Design and implementation | 128 / 19 (8) | 55 / 4 (4) |
| Generated files | 30 / 18 (2) | 23 / 14 (1) |
| Tests | 154 / 2 (5) | 180 / 0 (2) |
