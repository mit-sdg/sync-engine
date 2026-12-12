# Task: apply a cold read to one crate's docs

An independent reader read your crate's docs as a newcomer, without the code,
and judged the pictures above all. Its findings are in
`/mnt/dev-temporary/sync-engine/scratch/docs-review/<crate>/findings.md`, with
its renders beside them. Two agents apply them in turn: a writer for the text,
then an illustrator for the pictures. Your prompt says which one you are, and
which new pictures the lead chose.

## The writer

Follow [`crate-docs-revise.md`](crate-docs-revise.md), with these additions:
- **Fix every text finding,** and every place where the findings say the text,
  a picture, and the code disagree. The reader didn't see the code and can be
  wrong, so check each claim against the code before you change anything.
- **Mark each chosen new picture** with `<!-- picture: what it should show -->`
  where it belongs, after the terms it uses. Base the comment on the
  findings' description, corrected against the code.
- **Leave picture lead-in sentences and alt text to the illustrator,** unless
  they are wrong now; then fix them and say so.
- **Write your report** to `docs-review/<crate>/text-report.md` beside the
  findings:
  - the findings fixed;
  - the ones not fixed, and why;
  - the picture changes the illustrator must make, including names or values
    you changed in the text that a picture shows;
  - code problems.

## The illustrator

Follow [`crate-visuals.md`](crate-visuals.md), with these additions:
- **Read** the findings' picture sections, then the writer's
  `text-report.md`.
- **Fix each picture the findings mark "fix"** as they say, after checking the
  claim against the code. Change a "keep" picture only for an error the
  writer's report lists.
- **Draw a picture at each `<!-- picture: -->` comment.**
- **Dark mode:** guides, arrowheads, and faint fills must stay visible on
  GitHub's dark background.
- **Markdown:** edit only picture lead-ins, alt text, and the picture
  comments you replace.
- **Write your report** to `docs-review/<crate>/pictures-report.md`.

## Rules for both

- **Where:** the shared worktree
  `/mnt/dev-temporary/sync-engine/worktrees/docs-all`, with
  `CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/docs-all`. Other
  agents edit other crates there at the same time; change only your crate's
  docs.
- **Scratch and PNGs:** under
  `/mnt/dev-temporary/sync-engine/scratch/docs-review/<crate>/apply`. Don't
  write to `/tmp`.
- **Git:** don't commit or push, and don't run git commands that change the
  index or the working tree.
- **Checks:**
  - every relative link and image path resolves;
  - `cargo test -p <crate>` passes;
  - `cargo doc -p <crate> --no-deps` builds.
