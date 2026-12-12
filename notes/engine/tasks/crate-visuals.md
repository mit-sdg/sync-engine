# Task: pictures for one crate's docs

Read your crate's `README.md` and `docs/`. The writer left HTML comments
`<!-- picture: ... -->` where a picture would help. The model is
`crates/concept/`: its four pictures (`crates/concept/docs/images/`) show
relationships a reader can't get from text: names wired to what they became,
a state drawn as sets, a tree before and after a fix, and every edit tried on
a line.

## What a picture should be

- **It shows** structure, relationships, a mapping, a before and after, or a
  flow of data. Not text in boxes, and not a pipeline whose boxes only repeat
  the module names.
- **It makes one idea obvious at a glance,** and answers a question a newcomer
  would ask.
- **Use the picture spots as hints.** Skip a spot that doesn't earn a picture,
  and add one where a picture would clearly help. Two or three strong pictures
  beat many weak ones; a small crate may need one or none.
- **It's accurate to the current code.** Check anything a picture claims by
  running the example it shows.
- **Its example matches the example the docs use,** with the same names and
  the same line numbers.

## How it looks

- **Hand-written SVG,** with text as real `<text>` elements:
  - sans-serif: `system-ui, -apple-system, "Segoe UI", Helvetica, Arial,
    sans-serif`;
  - monospace: `ui-monospace, SFMono-Regular, Menlo, Consolas, monospace`.
- **Flat and calm:** neutral grays and one accent (two at most). No gradients,
  shadows, icons, emoji, arrows used as decoration, or sentences inside the
  picture. Consistent strokes and spacing.
- **Size:** about 800–900 px wide, with text at least 13 px.
- **Light and dark:** it must read well on GitHub's themes. Use
  `@media (prefers-color-scheme: dark)` inside the SVG.
- **Check each one yourself:** render it to PNG with `rsvg-convert`, light and
  dark, and look at it. Fix overlaps, clipping, and crowding, and validate the
  XML.

## Placing them

Put each SVG in your crate's `docs/images/`. Replace the matching picture
comment with the image:
- a sentence before it says what it shows;
- alt text describes what it shows.

Remove picture comments you chose not to fill. You may edit the Markdown only
to place pictures and their lead-in sentences.

## Rules

- **Where:** work in the shared worktree
  `/mnt/dev-temporary/sync-engine/worktrees/docs-all`.
  - **Build directory:** `CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/docs-all`.
  - **Scratch and PNGs:** under
    `/mnt/dev-temporary/sync-engine/scratch/docs-all/<crate>-visuals`.
  - Don't write to `/tmp`.
- **What you may change:** only your crate's docs. Other agents work in the
  same worktree.
- **Git:** don't commit or push, and don't run git commands that change the
  index.
- **Report, for each picture:** its file, its section, and the PNG paths (light
  and dark).
