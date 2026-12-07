# Advisor round 20, round 3: the composition language, v8

A confirmation round. Your round-2 reviews of v7 are in `1-responses.md`
(Neon HAPPY; Astra NOT HAPPY on three items; Opus NOT HAPPY on one). v8
answers them; its section 12 lists the changes:

- members are checked by the called signature: an action taking a member of
  its own concept's sets refuses with a generated `<Type>NotFound` (let
  through in requests, a fault in reactions unless handled); queries find
  nothing; parameters are checked for kind only; the "client identity
  without a lookup" warning is gone;
- no `limit` / `offset` where a view promises exactly one row;
- `after` runs end done or failed, committed, so effects happen at most once
  and recovery never repeats a failure;
- `x in Concept.Set` (top-level owned sets, matching member type); `and` /
  `or` narrow left to right; secure random tokens; `when started` ordering;
  the runtime sibling check covers adding and removing the same member.

Read `notes/compositions/drafts/language-v8.md` (paths under
`/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/`). The examples are
unchanged (`language-v6-examples.md`); under v8, Q6 and Q7 may drop their
extra lookup lines.

Send back: whether your round-2 items are resolved, anything that **must**
still change (with a snippet), and **Verdict: HAPPY** or **NOT HAPPY**. Under
about 500 words.
