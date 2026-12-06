# Advisor rounds

Each design question that went to advisory models has its own folder. A
folder holds the self-contained brief each advisor read, and their answers
saved verbatim. Later rounds on the same question are numbered within the
folder (`1-brief.md`, `2-revised-brief.md`, `3-final-brief.md`).

Advisors read only the brief file and answer directly; they do not explore the
repository (code reviews are the exception: reviewers read the code but do not
edit it). The decision itself is recorded in the topic file listed below,
not here.

| # | Date | Question | Advisors | Outcome | Recorded in |
| --- | --- | --- | --- | --- | --- |
| [01](01-subsets-and-stages/) | 2026-12-04 | Subsets of subsets, and "exactly one of a group" | Opus 5.5, GPT-6.2 Astra, Gemini 4 Neon | One-qualifier subset names; stages as "exactly one", checked at commit; containment as a sentence. The group sentence was later replaced by classifications. | [ssf/04-subsets.md](../ssf/04-subsets.md), [ssf/05-classifications.md](../ssf/05-classifications.md) |
| [02](02-fixed-choices/) | 2026-12-05 | Fixed choices (enums) in signatures | Opus 5.5, GPT-6.2 Astra, Gemini 4 Neon | Signatures carry stage values tied to the state; no free-standing choice lists. Led, after review, to classifications as fields. | [ssf/05-classifications.md](../ssf/05-classifications.md) |
| [03](03-singletons/) | 2026-12-05 | What a singleton means (3 rounds) | Opus 5.5, GPT-6.2 Astra, Gemini 4 Neon (round 1); Fable 5.2 replaced Neon in rounds 2–3 | Plain = exactly one from the end of startup; `optional` = may be absent; startup is a flow; per-singleton starting values; no `installed` event. All accepted. | [ssf/06-singletons.md](../ssf/06-singletons.md) |
| [04](04-singleton-subsets/) | 2026-12-05 | Keep singleton subsets? (3 rounds) | Opus 5.5, GPT-6.2 Astra, Fable 5.2 | Keep them (top level = count × kind); a singleton with a reference stays as the alternative; `try_get()` during startup. All accepted. | [ssf/06-singletons.md](../ssf/06-singletons.md) |
| [05](05-uniqueness/) | 2026-12-05 | Uniqueness (3 rounds) | Opus 5.5, GPT-6.2 Astra, Fable 5.2 | Lists, `unique` on a stage, stored-form equality and normalizing decoding, Promise 5, no whole-collection uniqueness. All accepted. | [ssf/07-uniqueness.md](../ssf/07-uniqueness.md) |
| [06](06-identities/) | 2026-12-05 | Where identities come from (3 rounds) | Opus 5.5, GPT-6.2 Astra, Fable 5.2 | Identity promises; credentials as values with hashed tokens; engine design for counters, wire encoding, restores. All accepted. | [ssf/08-identities.md](../ssf/08-identities.md) |
| [07](07-email-voice-review/) | 2026-12-05 | Does every sentence of the SSF email sound human? | GPT-6.2 Sol | Most fixes applied to the email. | [proposals/2026-12-ssf-email/email.md](../proposals/2026-12-ssf-email/email.md) |
| [08](08-code-guidelines-and-parser/) | 2026-12-06 | Code guidelines, and how to parse `.concept` files | GPT-6.2 Astra, Fable 5.2 | Hand-written layout reader + pest grammar for line forms (Astra; Fable preferred hand-written matching until nested expressions arrive); guidelines revised from 11 to 18. | [engine/01-parsing.md](../engine/01-parsing.md), [engine/code-guidelines.md](../engine/code-guidelines.md) |

Gemini 4 Neon ran out of quota on 2026-12-05 (reset about 73 hours later), so
Fable 5.2 took its place.
| [09](09-code-review/) | 2026-12-06 | Code review of the `spec` crate: bugs, and simpler, shorter code (3 rounds) | Opus 5.5, GPT-6.2 Astra, Fable 5.2 | Round 1: about 20 bugs (explicit singular drops the qualifier, modifier order, wrapped classifications, dropped state lines, classification type collisions); fold uniques and warnings into one pass per block; keep rejected things instead of tracking them; one subset index; merge the layout modules. Applied through tasks review-1a and review-1b. Round 2: round-1 fixes confirmed; stage-collision cascades, over-suppression by the rejected list, the indented header, a BOM, unknown-section bodies; local simplifications. Applied through task review-2-fixes. Round 3 (a short check): round-2 fixes confirmed; two remaining cascades (a classification on a duplicate field; lines before the first section) and a header-less file starting with a misspelled section. Applied through task review-3-fixes. No fourth round. | [engine/tasks/](../engine/tasks/), [engine/02-checking.md](../engine/02-checking.md) |
| [10](10-independent-review/) | 2026-12-06 | Independent review rounds of the `spec` crate until every reviewer is happy: bugs, less code, fewer but stronger and faster tests | Fresh Opus 5.5, GPT-6.2 Astra, Fable 5.2 each round (no earlier reviews shown) | Round 1: all NOT HAPPY; fixes in task independent-1-fixes. Round 2: all NOT HAPPY (recovery cascades, test speed); fixes in task independent-2-fixes. Round 3: all NOT HAPPY (smaller recovery and warning bugs); fixes plus stage inheritance in task independent-3-fixes. Round 4: Astra and Sol (Opus and Fable hit usage limits), both NOT HAPPY; fixes in task independent-4-fixes. | [engine/tasks/](../engine/tasks/) |
| [11](11-recovery-design/) | 2026-12-06 | A design for error recovery: the block structure with the fewest corrections, one name table with failed entries, the rule as a property test | GPT-6.2 Astra, GPT-6.2 Sol (Claude models out of quota) | In progress. | [engine/03-recovery.md](../engine/03-recovery.md) |
