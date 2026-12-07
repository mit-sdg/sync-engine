# Advisor round 20, round 7: what to change after the weirdness checks

You were all HAPPY with v11 (`notes/compositions/drafts/language-v11.md`).
Since then, two fresh reviewers stress-tested it on commons' oddest cases:
`notes/compositions/drafts/weirdness-ergonomics.md` (19 more commons
compositions written in v11) and
`notes/compositions/drafts/weirdness-adversarial.md` (surprising rule
interactions). Paths are under
`/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/`.

**The lead designer's lens for this round:** keep the language as small as
possible while very comfortable to use. Each proposed change must earn its
place: either it prevents a silent wrong answer, or it removes real friction
at almost no cost. Prefer rules over syntax, and fewer rules over more.

## The proposed changes, with my triage

**Do: each prevents a silent wrong answer; no new syntax.**

1. **`optional` on view header fields:** `view inbox(user) : many
   (notification, kind, optional post)`. A lookup that fills an `optional`
   field keeps the row with `null`; any other lookup that finds nothing drops
   the row; the build requires `optional` on every field that can be null.
   (Today a forgotten `otherwise none` silently drops rows: posts on a user
   page, inbox rows, gradebook cells.)
2. **A several-column action output cannot be answered or passed whole;** pick
   a column or take it apart. (`linked = Rostering.claimSeat(…)` then
   `answer (seat: linked)` compiles today and answers a nested object.)
3. **`exists` / `no` never raise a generated `NotFound`** (a probe finds
   nothing instead), and **`x in Concept.Set` narrows the rest of an `and`**,
   as `exists` does; a build hint marks other condition lines that can raise
   a generated code. (Today `exists Posting.post(post)` can fail the request
   with `PostNotFound`.)
4. **State the surprising rules:** a `for each … where` guard runs per row
   when the row is reached; in `after` and startup flows there is no request,
   so `fail` marks that run failed; `order by` / `limit` / `offset` come last
   in a view body.

**Do: cheap, removes friction, no new syntax.**

5. Requests get their own namespace (a request named `grant` no longer
   clashes with `grant = Roling.grant(…)`).
6. Answers of one request that differ only by missing fields unify, with
   `null` in the gaps (GetProfile shows `email` only to some readers).
7. Taking a row apart works with `otherwise`:
   `(username, email) = Authenticating.getById(user) otherwise UserNotFound`.

**Borderline (I lean keep).**

8. A call with exactly one part may omit its label: `isReadable(question)`
   instead of `isReadable(post: question)` (about 22 labels in 19
   compositions; a second way to pass an argument).

**Drop: more language for rare cases.**

9. `request linkUser(session, seat, user as target)`, a local name for a
   request input (2 commons requests; "a name is bound once" already catches
   the habitual slip; teach naming instead).
10. `include all from t` (reopens the implicit-fill trap rejected in rounds
    1, 2 and 5; repeating a few field names is clearer).

**Covered by 1:** requiring `otherwise skip` / `otherwise none` on every
declarative binding. **Tooling only, no language cost:** the flow tree shows
reactions in two phases (decide, then act), warnings name the write and the
read; every refusal is traced to the action raising it; teaching material
shows `after` with a working and a broken example side by side.

## What to send back

1. For each of 1–10: **must**, **keep** (comfort worth its cost), or
   **drop**, with one line of reason. Disagree with my triage where you do.
2. Anything in the two reports I missed that must change.
3. **Readiness:** with the changes you would keep, is the language ready to
   implement all of commons (with the concept changes in
   `notes/compositions/drafts/concept-changes-before-after.md`)? Your
   confidence, and what would most likely go wrong.
4. **Verdict: HAPPY** or **NOT HAPPY**.

Under about 700 words.
