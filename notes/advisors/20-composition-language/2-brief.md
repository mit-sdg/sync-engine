# Advisor round 20, round 2: the composition language, v7

Same task as round 1 (`1-brief.md`): review the composition language until we
all genuinely like it. Your round-1 reviews of v4 (all three NOT HAPPY, all
close) are in `1-responses.md`.

## What changed since your review

- **v5** answered your must-change items: missing values never make a
  condition true (`=`, `in`, conditions false; `!=`, ordering, `not` on a
  maybe-missing value need the author to say what missing means; a `none`
  literal); an unhandled refusal in a reaction is a fault, never an answer
  code; handlers catch only their own call's refusal, undo its writes first,
  and may supply the output; `after` runs are recorded in the triggering
  commit, run once, ordered, independent, and cycles through `after` are
  errors; `commit error` replaces `answer error`; `if let`; total `: (fields)`
  views; `include` names its fields; multi-key `order by`, `limit`, `offset`;
  typed request inputs; a runtime check in tests for two siblings setting the
  same field to different values; full computation signatures.
- **v6** came from rewriting the 32 examples in v5: checking identity inputs
  for membership when a request is decoded changed 8 of 10 commons answers
  and revealed existence before permission checks, so inputs are now checked
  for kind only and membership is the body's question, in its own order.
  Sessions are token values. `include author, title from p`. `when started`
  for what must exist from the start (commons' forum becomes an identity).
- **v7:** `x in Concept.Set` (membership in an owned set without a query);
  lines continue onto `otherwise` and `on`; settled readings (section 12).

With v6, every one of the 10 example requests answers as commons does,
except three cases where commons itself was undefined or timed out.

## What to read

- `notes/compositions/drafts/language-v7.md` (section 12 lists v5–v7
  changes).
- `notes/compositions/drafts/language-v6-examples.md` (the 32 examples in v6;
  v7 changes only rules, plus `seat in Rostering.Seats` in Q7), especially its
  closing "What v6 showed".

## Questions

1. Are your round-1 must-change items resolved? If not, which and why.
2. `include`: always name the fields (current), or also allow `include from
   p` when it fills every header field the body does not bind (it repeats
   less; Opus asked for explicit names in round 1)?
3. `x in Concept.Set`, sessions as token values, `BadInput` for a
   wrong-kind identity, and "concepts need no not-found refusals for their own
   identities": right?
4. Anything else that must change before you would gladly teach and build
   this.

## What to send back

Must change (with a snippet), should change, nits, answers to 1–4, and
**Verdict: HAPPY** or **NOT HAPPY**. Under about 900 words.
