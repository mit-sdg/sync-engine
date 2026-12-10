# Round 35: do `Rule:` lines still earn their place in SSF?

Answer only, no edits. You may read the repository at /home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon
(branch rust-engine). Background: `notes/ssf/introduction.md` (the SSF proposal; sections 7 to 9 are
about what the engine checks, what SSF doesn't promise, and tempting mistakes), `notes/ssf/examples.md`,
`notes/ssf/discussion.md` (item 19), and the forum's concepts in `example-apps/forum/app/concepts/`.

## Where we are

A concept's state can carry `Rule:` lines: prose the engine never checks. The engine checks four things at
every commit (references point to members, required fields are present, a subset-typed field holds a
member of the subset, uniqueness holds). Everything else is kept by the actions.

After a review of the example concepts, the lines that only restated the structure ("a password is never
stored; only a verifier is kept", when the state holds only a verifier) or repeated a refusal were
removed. The forum went from 27 `Rule:` lines to 11; the examples have 1. Commons, written in the old
language, has 270. The 11 that remain fall into four kinds:

1. **A promise about the state that SSF can't express:** Tagging "a target's tags stand in the order they
   were applied, without repetitions"; Conversing "a node without a parent is the root of its
   conversation". These are the kinds of rule listed in the proposal's section 8 (no repeats in a list,
   the shape of a graph, ranges that must not overlap, sums that must balance).
2. **How actions behave:** Mailing's three lines on re-enqueuing and replaced generations; Notifying's "a
   notification remains until its recipient dismisses it" and "actions that name a recipient operate
   only on that person's notifications".
3. **How a value type behaves:** Mailing "recipient addresses are compared after trimming and
   lowercasing".
4. **Covering for a design smell:** Conversing "a reply is one level deeper than its parent" (a stored
   depth that could be computed); Tracking "unread items follow registration order" (order promised in
   prose on a `set`); Tracking "no action makes a seen item unread" (the action list already says so).

## The question

Should SSF keep `Rule:` lines, and if so for what?

- **(a) Keep them with one narrow job:** a promise about the state that SSF can't express, kept by every
  action and not checked by the engine. One line covers every action, including ones written later,
  which is the same argument that kept `unique` in the state rather than only in refusals. Kinds 2–4 move
  to action descriptions, value types, or better state.
- **(b) Drop them:** one less construct. Such promises would live in the purpose, the principle, and each
  action's refusals; a new action could miss one without the spec saying so.
- **(c) Something else** (for example, a different place for state invariants, or a form that a later
  checker or prover could use).

## Please answer

1. Which option, and why? What does each cost a concept writer, a reader, and a future formal checker?
2. If (a): what exactly the proposal should say a `Rule:` line is and isn't, in two or three sentences, and
   whether the checker should do anything with them (nothing, a warning for some pattern, ...).
3. Where should kinds 2 and 3 go instead, concretely (action descriptions, the purpose, value types)?
4. Anything in the four kinds above that you'd classify differently.
