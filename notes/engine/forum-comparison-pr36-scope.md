# Commons PR #36 scope

The [PR #36 patch](https://github.com/mit-sdg/commons/pull/36/files) at
`5c9bbdb` supplies the Commons counts for the
[feature comparison](forum-comparison.md). The Rust replay is
`54da8f23..55179057`.

Ranges use line numbers on the removed (`−`) or added (`+`) side of the
diff. Each range counts only changed lines. A whole-file exclusion counts
every changed line in that file. A shared line counts once if it carries a
public forum change, even if it also covers assignment mail, recipient
access, or delivery.

| PR file | Excluded changes | Reason |
| --- | --- | --- |
| `design/application.md` | +609–611 | Preview key lookup specification |
| `design/compositions/access/mail.md` | Entire diff (+80–86) | Administrator preview policy, including assignments |
| `design/compositions/forum/notifications.md` | +97 | Irreversibility after delivery. +98 also documents the scope of the content change, so the mixed line counts. |
| `design/concepts/Mailing.md` | Entire diff (−109–110, +109–110) | Preview key query specification |
| `generated/commons.md` | −683, +683, +1703, +2842–2863, −7288, +7327, +7343 | Generated preview query, computation, view, and request checks |
| `generated/commons.md` | +3381 | Generated recipient-specific audience check |
| `src/compositions/access/mail.ts` | Entire diff (−2, −7, −168, +2, +6, +8, +153–175, +184, +193) | Administrator preview policy and assignment exception |
| `src/compositions/forum/notifications.ts` | +123 | Recipient-specific audience check. The Rust baseline requires a readable post. |
| `src/computations/mail-content.ts` | +145–154 | Preview key parser |
| `src/concepts.ts` | +233, +420 | Preview key parser registration |
| `src/concepts/mailing/mailing.mongo.ts` | Entire diff (−168, +168–170) | Preview key query implementation |
| `tests/app/audience-release-notifications.test.ts` | Entire diff (−69, +69–74, +122–127) | Private staff audiences and assignment releases/previews |
| `tests/app/email-customization.test.ts` | +327–386 | Administrator preview test for a private group, including the added test boundary |
| `tests/app/forum-private-discussions.test.ts` | Entire diff (−110, −129, −135, +110, +129–131, +136, +138, +140, +171) | Private group mail and delivery eligibility |
| `tests/computations/mail-content.test.ts` | +11, +79–86, +88–96 | Preview key tests and assignment-only assertions |
| `tests/concepts/mailing.test.ts` | Entire diff (−39, +39–44) | Preview key query assertion |

The delivery eligibility assertions appear in the private-discussion test.

| Category | Full PR + / − / files | Excluded + / − | In scope + / − / files |
| --- | ---: | ---: | ---: |
| Design and specification | 35 / 8 / 4 | 13 / 2 | 22 / 6 / 2 |
| Concept code and registration | 7 / 1 / 2 | 5 / 1 | 2 / 0 / 1 |
| Compositions | 50 / 5 / 2 | 29 / 3 | 21 / 2 / 1 |
| Computations | 36 / 15 / 1 | 10 / 0 | 26 / 15 / 1 |
| Design and implementation total | 128 / 29 / 9 | 57 / 6 | 71 / 23 / 5 |
| Generated files | 47 / 6 / 1 | 27 / 2 | 20 / 4 / 1 |
| Tests | 150 / 9 / 5 | 104 / 5 | 46 / 4 / 2 |

`src/concepts.ts` counts as concept registration. Generated files and tests
have their own rows.
