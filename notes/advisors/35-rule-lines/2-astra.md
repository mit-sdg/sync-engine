# Round 35 · GPT-6.2 Astra

**Choose (a). Keep `Rule:` for a promise you can test by inspecting one committed state.** A writer states it once, and a reader reviewing a new action knows what that action must preserve. Dropping the line saves a keyword but scatters the obligation across action descriptions. A formal predicate language would give a checker something to evaluate, at the cost of notation every author and reader must learn. The remaining examples justify a place for prose. They do not yet justify that language.

**Proposed wording**

> A `Rule:` line states a condition that must hold in every committed state of this concept and that its SSF declarations cannot express. The concept's actions must preserve it, including actions added later. The engine treats the line as prose and performs no commit check for it.

Check the line's form and placement only. Skip wording-based warnings. A future verifier can report the rule as an outstanding obligation until somebody supplies a formal predicate. Treating its English text as a proved fact would be unsound.

**Where the existing lines belong**

- **Tagging** is the best example because one sentence does two jobs. Keep `Rule: no target's applied sequence contains the same tag twice.` The sequence itself records order. `addTag` already says where a new tag goes, and `getTags` says which order callers receive. The refusal explains what a caller sees on a duplicate. The rule also applies to any future bulk-import action.
- **Conversing** deserves a stronger rule. "A node without a parent is the root" still allows a disconnected cycle. If a conversation is a rooted tree, say `Rule: following parents from any node stays in its conversation and ends at that conversation's parentless root.` Stored depth is both a design smell and a genuine invariant. Keep the depth rule while the field exists. Computing depth removes the obligation.
- **Mailing** should describe generation changes on `enqueue` and stale reports on `markSent` and `markFailed`. Use the principle to illustrate what happens when a report arrives after replacement. Put trimming and lowercasing in the `Recipient` value type's contract if they define equality everywhere. If normalization occurs only on input, describe it on `normalizeRecipient` and the actions that apply it.
- **Notifying and Tracking** describe behavior over time. Put notification lifetime in the principle, including removal by `clearSubject`, and recipient scope on the affected actions. For Tracking, use `a seq of Registrations` if queries promise registration order. "Seen never becomes unread" needs a lifetime qualifier if it matters enough to keep in the principle: unregistering deletes the registration and its seen marks.
