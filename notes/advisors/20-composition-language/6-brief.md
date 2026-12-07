# Advisor round 20, round 6: confirmation of v11

Your round-5 reviews of v10 (Opus HAPPY; Astra and Neon NOT HAPPY, one or
two items each; all three chose option (d) for `each` / `for each` and bare
view conditions) are in `1-responses.md`. v11 answers them:
`notes/compositions/drafts/language-v11.md`, section 12, "From v10 to v11":

- `each` describes items (in `where`, view bodies, and lists in
  expressions); `for each` only loops over a block in steps;
- a missing argument follows the called part: an optional part receives
  `none`; a required part skips the call in a `where` section or view body
  (finds nothing) and needs a present value in a step (section 3);
- `include … from <lookup>` leaves the case out like `=`, unless `otherwise
  none`; including from a maybe-missing name or an optional column gives
  missing fields (section 3);
- view conditions stay bare, with a hint for a bare row-valued call and
  predicate naming (section 7);
- a view written in code returns `Result<…, NotFound>`, its handle's `: (…)`
  queries return `Result`, and its codes appear in the flow tree (section 7);
- a handler sits under a step with exactly one action call; the `homeFeed`
  example fixed; `where` as a guard explained (sections 6, 7).

Send back, in under 250 words: whether your round-5 items are resolved,
anything that must still change, and **Verdict: HAPPY** or **NOT HAPPY**.
