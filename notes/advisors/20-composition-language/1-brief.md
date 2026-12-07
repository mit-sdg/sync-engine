# Advisor round: the composition language (review until happy)

## Context

sync-engine builds applications out of **concepts**: small, independent
pieces of behavior, each with a state, actions that may refuse with a
declared code (`refuses NotADraft when …`), and queries (`: (…)`,
`: optional (…)`, `: many (…)`), written in `.concept` files. Concepts never
call each other. Each concept is implemented in Rust against generated
traits; faults (bugs) never reach concept code and are never handled by
compositions.

**Compositions** connect concepts. Decided so far: they are written in a text
language in `.sync` files and **compiled to Rust**; an application file lists
the concepts and fills their parameters (`Flagging [Target = Posting.Post or
Commenting.Comment]`); the language is a **hybrid**: declarative triggers and
reads, step-by-step request and reaction bodies.

An earlier version of the framework had a declarative composition language
embedded in TypeScript. A large course-forum application (commons) uses it:
184 request handlers, 41 reactions, 55 views, 75 response shapes. **When it
was taught at MIT, students often could not understand what was going on.**

**The lead designer's bar for the new language:** it must do everything
commons does, functionally (dropping forms such as labeled branches is fine),
be elegant and much easier to read and write, and hand work to Rust where
that is cleaner (computations). The board iterates with me until we all
genuinely like it.

## What to review

1. The language draft: `notes/compositions/drafts/language-v4.md` (all
   paths under `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/`).
2. The evidence: `notes/compositions/drafts/language-v3-examples.md` (v4
   changed only rules, not how these read): 32
   commons compositions (16 reactions, 10 requests, 3 views, 3 response
   shapes), each quoted exactly from the TypeScript source ("Before") and
   rewritten in v3 ("After"), with notes and a closing section on what v3
   still cannot express (v4 answers most of it; see its section 12). v1 and v2 of both files sit beside them, if you want
   to see how the draft got here.

Read only these files (and, if you need to check a commons detail, the source
under `~/Dev/commons/src/compositions/`); edit nothing.

## What to judge

1. **Completeness:** anything commons does that v4 cannot express, or can
   express only badly.
2. **Readability for students** new to concept design: could they say what
   each example does? Where would they stumble?
3. **Elegance and size:** anything to remove, merge, or rename; two ways of
   doing one thing; a rule that is hard to explain.
4. **Soundness and the engine:** the flow semantics (sibling heads read
   first, then bodies; depth first; `after` reactions; refusals; `fail` versus
   `answer error`), determinism, the static trigger graph, and whether it all
   compiles to plain Rust.
5. **Consistency** with the `.concept` syntax (signatures, names, `optional`,
   `many`).

## What to send back

- A ranked list: **must change** items first (with a short before/after
  snippet each), then **should change**, then nits.
- Answers to the questions in section 11 of the draft.
- **Verdict: HAPPY** (you would gladly teach and build this, apart from nits)
  or **NOT HAPPY** (the must-change items first).

Under about 1,200 words.
