# Anti-Slop Technical Writing & Documentation Guide

A concise rule set for generating and editing technical documentation, READMEs, API guides, runbooks, and release notes without AI tells. Synthesized from `ste-plain-writing` (ASD-STE100), `blader/humanizer`, `hardikpandya/stop-slop`, and `ai-engineering-cheatsheets`.

---

## Core Principle

Word blacklists fail because models swap banned words for synonyms while keeping the same vague sentence structure. Fix the **structure**, not just the vocabulary.

Write like a senior engineer explaining a system to a peer: state the mechanism, constraint, or trade-off directly, and stop.

---

## 1. The Writing System (Drafting Rules)

1. **One name per thing.** Pick one term for each service, flag, config key, or concept and reuse it identically. Do not cycle synonyms for variety.
2. **Actor before action.** Name who or what executes each step. Avoid passive voice and vague subjects.
   - *No:* "The queue is polled and retries are handled automatically."
   - *Yes:* "The worker polls the queue and retries failed jobs up to 3 times."
3. **One instruction per step.** In procedures and runbooks, never bury two actions or a hidden caveat inside a single sentence.
4. **State, don't stage.** Delete throat-clearing openers (*"It's worth noting," "Here's why this matters," "Let's dive into," "In today's landscape"*). Start with the fact, command, or constraint.
5. **Preserve facts; never invent context.** Keep exact identifiers, commands, paths, and numbers. Never fabricate benchmarks, flags, or "most teams" claims. Mark missing details `[VERIFY]`.
6. **Choose the right mode:**
   - **Strict mode** (runbooks, CLI/API references, error messages, safety warnings): short sentences, imperative verbs, zero filler.
   - **Standard mode** (READMEs, architecture docs, release notes, PRs): same clarity rules, with natural sentence-length variation.

---

## 2. Structural Tells to Eliminate

### Contrast & Framing Tells
- **Not-X-but-Y contrasts:** *"This isn't just a linter; it's a complete code-quality paradigm."*
  - **Fix:** State what it does directly. *"This tool lints and formats AST nodes."*
- **False agency:** Inanimate objects performing human verbs (*"The architecture enables," "The data tells us," "The config ensures safety"*).
  - **Fix:** Name the concrete mechanism. *"Setting `strict=true` rejects unsigned tokens."*
- **Significance inflation:** Puffing up routine features with marketing adjectives (*"robust," "seamless," "supercharge," "cutting-edge"*).
  - **Fix:** Replace adjectives with limits, latency, capacity, or behavior (*"in-memory LRU cache capped at 512 MB"*).

### Rhythm & Closure Tells
- **One-line mic-drop closers & recap loops:** Ending every section with a tidy takeaway (*"In summary, configuring timeouts ensures reliability"*).
  - **Fix:** Say it once. End on the final technical detail, edge case, or next step.
- **Superficial `-ing` tails:** Trailing participle clauses that add no mechanism (*"...ensuring optimal performance and scalability"*).
  - **Fix:** Cut the clause or state the measurable effect.
- **Forced triads (Rule of Three):** Padding a 2-item list with a filler 3rd item for symmetry.
  - **Fix:** Match the list length to the actual facts.

### Formatting Tells
- **Bold-label lists:** Lists where every bullet starts with a bold label and colon (`- **Performance:** Performance is faster...`).
  - **Fix:** Convert to plain prose or strip the redundant label.
- **Decorative headings & dividers:** Title-cased headings written for effect (*"The Architecture, At a Glance"*), emoji prefixes (🚀, ✨, 💡), arrows (`→`), or horizontal rules between every section.
  - **Fix:** Use sentence case and name what the section holds (*"How the worker processes jobs"*).
- **Em-dash overuse:** Using `—` as a default connector in every paragraph.
  - **Fix:** Use periods, commas, or parentheses.

---

## 3. Quick Reference: Smell -> Fix

| Smell | Example | Fix |
| :--- | :--- | :--- |
| **Staged opener** | "It's worth noting that the API rate-limits requests." | "The API rate-limits requests to 100/min." |
| **Not-X-but-Y** | "It didn't fail silently. What it did was corrupt the index." | "It corrupted the index." |
| **False agency** | "The middleware empowers teams to secure routes." | "The middleware validates JWTs before routing requests." |
| **Puffed claim** | "Leverage our seamless caching layer for blazing speed." | "Enable Redis caching to cut repeated read latency from 120ms to 8ms." |
| **Bold-label list** | "- **Security:** Uses TLS 1.3.<br>- **Speed:** Low overhead." | "The proxy encrypts traffic with TLS 1.3 and adds under 2ms of overhead." |
| **Recap closer** | "By following these steps, you ensure a smooth deployment." | *(Delete the sentence.)* |

---

## 4. The Two-Pass Editing Checklist

Before finalizing any generated documentation, run these two passes:

1. **The Cut Test:** Delete adjectives, adverbs, and introductory clauses. If the sentence only gets shorter without losing technical precision, leave them deleted.
2. **The Survivor Audit:** Scan specifically for the five tells that most often survive a first rewrite:
   - [ ] `Not X, but Y` contrasts (including across two sentences)
   - [ ] One-line summary closers at the end of sections
   - [ ] Forced 3-item lists
   - [ ] Bold-lead-in bullets (`- **Label:** ...`)
   - [ ] Dropped or altered facts, numbers, flags, or constraints