# Task: replay commons PR #36 on the new forum

The lead designer wants a like-for-like measure of what a feature costs in
each version: take a real commons pull request, make the same behavior
change in the new forum, and compare the lines changed. Start with one PR,
done carefully.

**PR #36, "Include the author and full message in forum notification
emails"** (`gh pr view 36 -R mit-sdg/commons`, `gh pr diff 36 -R
mit-sdg/commons`; read only, nothing is posted). In commons it changes the
design notes (`design/application.md`, `design/compositions/access/mail.md`,
`design/compositions/forum/notifications.md`, `design/concepts/Mailing.md`),
the source (`src/compositions/access/mail.ts`,
`src/compositions/forum/notifications.ts`, `src/computations/mail-content.ts`,
`src/concepts.ts`, `src/concepts/mailing/mailing.mongo.ts`), generated files,
and tests.

## What to do

1. **Understand the behavior change** from the PR (description, diff,
   tests): what a notification email contains before and after.
2. **Make the same change in the new forum** (`example-apps/forum`): its
   compositions, computations (`computing.rs`), and concepts as needed, the
   way the new language would naturally express it (not a line-by-line
   translation). If the PR's base differs from the version the forum was
   ported from, change the forum's current behavior to match the PR's
   *after* behavior and say what differed.
3. **Tests:** port the PR's tests that check this behavior (the email
   contents for the cases they cover); the forum's other tests and its
   fixture replay stay green.
4. **Count both sides by category** and write a short report: design or
   specification lines, concept code, compositions, computations, generated
   files (counted apart, not in the total), and tests (counted apart),
   additions and deletions, files touched. Commons from the PR's own diff;
   the new forum from your diff. Note anything that is not like for like.

## Rules

Don't change the engine, codegen, or the language; if the change needs
something they lack, stop and report it. Don't commit or edit `notes/`.
Commons is read-only.

## Report back

The behavior change in two sentences, the new forum's diff in full, the
table, and what was not like for like.
