# Task: the notes state the current design

The lead designer's rule: notes state what is true now. No dated decisions,
no change history, no legacy. Most notes outside `notes/ssf/` are still
written as design logs, with dated sections ("After the review (decided
2026-12-08)"), advisor-round attributions, superseded designs next to the
current ones, and format version histories. Rewrite your files so each says
what the engine, language, and forum are and do today, and why.

## Your files

Each worker owns one group and edits only those files:

- **A:** `notes/engine/01-parsing.md`, `02-checking.md`, `04-codegen.md`,
  `05-store.md`, `code-guidelines.md`, `notes/engine/README.md`
- **B:** `notes/engine/03-recovery.md`, `08-persistence.md`,
  `09-group-commit-and-parallel-reads.md`, `12-migrations.md`,
  `13-background-snapshots.md`
- **C:** `notes/engine/06-running-compositions.md`, `07-http-transport.md`,
  `10-effects-and-drivers.md`, `11-request-keys.md`
- **D:** `notes/engine/roadmap.md`, `forum-comparison.md`,
  `forum-before-after.md`, `forum-port.md`, `forum-comparison-pr36-scope.md`,
  `forum-comparison-pr59-scope.md`, `notes/README.md`,
  `notes/open-questions.md`
- **E:** `notes/compositions/*.md`, `notes/spec/*.md`

## How

- **Delete:** dates; "decided", "after the review", "round N", and who
  proposed what; "replaces", "used to", "no longer", "at first", "now";
  superseded designs; format and version histories; and alternatives nobody
  is reconsidering.
- **Keep:**
  - the current design and the reasons for it, stated as reasons ("edits name
    members, so a move writes one member"), not as history;
  - open questions;
  - measurements of the current build, naming the commit and conditions
    instead of a date;
  - "Not chosen" only for an alternative likely to come up again, one line
    each.
- **Merge** every "after the review" section into the part of the note it
  belongs to. A note reads top to bottom as one current description.
- **Verify against the code.** Read the code behind every behavior a note
  claims. Fix claims that are wrong, and drop claims about things that don't
  exist. Add what exists but is missing only when it's central to the note.
  List every correction in your report.
- **Roadmap (D):** what exists, what comes next, and ideas for later; no
  milestone history. Keep the file name: the regular progress checks read it.
- **Forum comparison files (D):** keep the comparison and its numbers, tied
  to the commits measured. If a file only scoped a comparison that no current
  note uses, say so in your report instead of deleting it.
- **Style:** plain, short sentences, in the present tense, using SSF's words.
  `notes/ssf/` is the model, and the "Sequence order" section at the end of
  `notes/engine/08-persistence.md` is an already converted example. There's
  no length target; shorter is welcome when it's history that goes.
- **Links:** keep file names. Before removing or renaming a section, search
  `notes/` for links to it. Don't edit other files; list each broken link (its
  source and the new target) in your report.

## Rules

- **Off limits:** `notes/ssf/`, `notes/engine/tasks/`, `notes/advisors/`,
  `notes/archive/`, `notes/proposals/`, and code.
- **No builds, tests, or benchmarks:** other work may be running. Reading code
  is fine.
- **No git commands:** edit the files in place in
  `/home/agent/.paseo/worktrees/1n7s1ror/horrible-baboon`; the lead reviews the
  diff.
- **Report:** per file, what went and what was corrected against the code, the
  links to fix, and line counts before and after.
