# Advisor round 20, round 8: final confirmation of v12

Your round-7 answers (all HAPPY, conditionally) are in `1-responses.md`. v12
applies them: `notes/compositions/drafts/language-v12.md`, section 12, "From
v11 to v12". Where you split, I took the smaller and safer option:

- #3: `exists` / `no` only on calls that may find nothing (never on a `: (…)`
  query); membership through `x in Concept.Set`, which narrows the rest of an
  `and`; a hint on condition lines that can raise a generated `NotFound`.
- #4: `for each … where` filters once when the loop starts; check again at
  each row with an `if` inside.
- #6: no implicit unification: a missing answer field is written
  `email: none` and takes its type from the other answer.
- #9: `user as target` is in (two of three).

Section 11 now lists the known gaps (a required-but-nullable input;
identity-to-text conversion, avoided by a concept redesign).

Send back, in under 200 words: anything that must still change, and
**Verdict: HAPPY** or **NOT HAPPY**.
