# Weirdness and ergonomics check of the composition language (v11)

You are a fresh reviewer: you have not seen this language before. That is the
point. We want to know where it reads oddly, where it is awkward to write,
and where it surprises.

## Read

- The language: `notes/compositions/drafts/language-v11.md` (paths under
  `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon/`).
- How it looks on real code: `notes/compositions/drafts/language-v11-examples.md`
  (32 commons compositions, before and after).
- The application it must express: commons, at `~/Dev/commons` (read-only):
  compositions in `src/compositions/`, their prose in `design/compositions/`,
  concepts in `src/concepts/` and `design/concepts/`.
- Where earlier sweeps found the hard and odd cases:
  `notes/compositions/drafts/sweep-forum.md` and
  `notes/compositions/drafts/sweep-access-course-tasks.md` (their section 2).

Edit nothing except the one report file named in your instructions. Do not
run builds; there is no compiler yet.

## The bar

The language must express everything commons does, functionally, and be much
easier to read and write than the earlier TypeScript language (students at
MIT found that one hard to follow). It should stay small. Decided and not up
for review: flows are transactions; the hybrid of declarative `where`
sections and views with step-by-step request bodies; compilation to Rust.

## What to report

A ranked list, most important first. For each item:

- **what:** the weird or awkward thing, in one sentence;
- **where:** the commons composition (file and lines) and your v11 code for
  it;
- **why it matters:** what a student would misread or get wrong, or what an
  author would find tedious;
- **fix:** the smallest change (syntax preferred over meaning), with the code
  before and after; or "leave it", with the reason.

End with the five changes you would make first, and your overall view: would
you be glad to teach this to students new to concept design?
