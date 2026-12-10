# Round 35 · Opus 5.5 (condensed faithfully from its answer)

**Verdict:** (a), widened slightly: a `Rule:` line is a promise every action must keep, and it may be about
how the state changes as well as what it is.

1. **Why.** `Rule:` lines are the only place a cross-action promise is written once. Dropping them (b)
   pushes the promise into every action: each must remember it, a new action can silently break it, and a
   reader has to collect the actions to find it (the argument that kept `unique` as a declaration). A
   formal form (c) is premature: commons has 270 lines, our concepts about 6 real ones; nothing yet shows
   which forms a checker or prover needs. Costs: (a) one line plus judging whether structure could say it,
   one place for readers, obvious targets to formalize later; (b) repetition, rebuilding, nothing to start
   from; (c) a notation to learn now, designed before the needs are known.
2. **Wording:** "A `Rule:` line states a promise about the concept's state, or about how the state may
   change, that SSF can't declare. Every action, including ones written later, keeps it, and the engine
   doesn't check it. It isn't for what a single action does, how a value type compares, or anything a
   declaration, a refusal, or a query already says." The checker does nothing with them (phrase-matching
   warnings would be fragile).
3. **Kinds 2 and 3.** Mailing: "one key identifies one logical message" restates `unique Key` (delete);
   re-enqueuing and generations go in `enqueue`'s description; stale reports in `markSent` and
   `markFailed`; recipient normalization in `enqueue` ("normalizes the recipient (trimmed, lowercased)"),
   as `normalizeRecipient` already says; SSF shouldn't grow a place for describing value types. Notifying:
   "actions that name a recipient operate only on that person's notifications" is a precondition; each
   such action refuses explicitly (`refuses NotRecipient when the notification is someone else's`).
4. **Classified differently.** Notifying's "a notification remains until its recipient dismisses it or
   clearSubject removes it" is a transition promise (only these actions remove a notification), which a
   future action could break: keep it under the widened definition. Tracking's "no action makes a seen
   item unread" likewise: keep as "a seen item never becomes unread"; section 8's "transitions stay with
   the actions" should add "with a `Rule:` line when every action must keep it". Tagging mixes kinds:
   "in the order applied" is behavior (the add action appends to a `seq`), "without repetitions" is a real
   rule. Conversing's "a node without a parent is the root" may be a design smell: with `a Kind that is
   Root or Reply`, `a set of Reply Nodes with a parent Node`, and root nodes `unique conversation`, "no
   parent" means root by construction; what remains for a rule is that a parent lies in the same
   conversation and there are no cycles, a real graph-shape rule missing today. Tracking's order should be
   a `seq` and Conversing's depth a query. After these changes the forum has about five real rules.
