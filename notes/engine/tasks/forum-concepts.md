# Task: the forum's concepts after the review

Decided by the lead designer on 2026-12-10. Three reviewers (Opus 5.5, GPT-6.2
Astra, Gemini 4 Neon) reviewed the SSF example concepts; their findings and the
time rule are now in `notes/ssf/introduction.md` (section 3 for time) and
`notes/ssf/README.md` ("Decisions since the group meeting"). The forum's own
concepts should follow them. The forum no longer has to match commons' API or
frontend: better design wins.

## 1. Time, in every forum concept and composition

An action that records when something happened reads the current time from
the engine (the time of the request, the same for every action in it). It
takes a `Time` input only when someone chooses the time (a due date, when a
timer should fire) or to carry an earlier moment into a later request (an
`after` reaction recording its trigger's time). So drop `at: Time` inputs that
the compositions fill with `at: now` (13 of them in 8 composition files), and
their pass-through in reactions within one request (for example
`Revising.record(..., at)` after `Posting.create`). Spec wording says "the
current time", never flows.

## 2. The five concepts in `notes/ssf/examples.md`

Authenticating, Sessioning, Flagging, Bookmarking, and Tagging there are the
target for the forum's versions. Keep a forum-only query or action only where
the forum needs it, and say so in your report:

- **Authenticating:** no cryptographic recipe or UTF-16 wording in the spec
  (keep only what's observable: passwords aren't stored, a wrong password and
  an unknown username are refused alike); no `VerifierUnavailable` refusal (a
  failure there is a fault); no `resolveIdentity` or `search`; no `Email`.
  Email already lives in Profiling: read it there (notifications do). User
  search belongs with display names in Profiling, or goes if only the old
  frontend used it. `getUserCount` may stay for the first-admin rule.
- **Sessioning:** `start(User) : (Session, Token, expiresAt: Time)`,
  `end(Token)` with no output, and a query answering expired sessions for the
  expiry path.
- **Flagging:** `uphold(Target)` and `dismiss(Target)` instead of
  `resolve(Target, Outcome)`; `getFlags` answers `stage`.
- **Bookmarking:** no tie-break promise its set can't keep.
- **Tagging:** action descriptions say what's observable, not how rows come
  and go.

## 3. Across all forum concepts

- Drop outputs that only echo an input (`clearItem(Item) : (Item)`).
- Drop `Rule:` lines that only restate SSF ("items are opaque identities").
- **Hosting** describes Commons' wiring (staff, roles, pins, startup), not
  behavior of its own. Rewrite it on its own terms, or remove it if roles and
  pins can treat "no scope" as the whole forum; choose the smaller sound
  change and report it.

## 4. Stores, tests, and the benchmark

- If the stored schema changes (Authenticating loses `email`, for example),
  add the schema-history file and a migration step; existing data must not be
  lost (emails are already in Profiling).
- The fixture replay no longer has to match commons' answers: make it the
  forum's own regression suite, updating the expected answers of requests
  whose API changed, and keep every unchanged step as it is.
- Update the benchmark client to the new API and rerun it (single core, 1 to
  100 clients) to show no regression; benchmark only when nothing else heavy
  runs (`pgrep -af 'cargo (test|build|clippy|doc)|bench'`).

## Rules and done means

Follow `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
dependencies. Don't commit, push, or edit `notes/` (report any place where
`notes/ssf/examples.md` and the forum must differ). No legacy code: no old
request names kept as aliases. Workspace tests, clippy with `-D warnings`,
`fmt --check`, docs; persistence and crash tests five runs in a row. Report
what changed per concept, the API changes, net lines, and the benchmark.
