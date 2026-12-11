# Task: visuals for the `concept` crate docs

The `concept` crate reads a `.concept` file and returns the written concept
(where each name appears), the schema (what it means), and diagnostics. When
a line has a small slip, it repairs the line by one edit and keeps reading.
Read `crates/concept/README.md`, `docs/how-it-reads.md`, and
`docs/reference.md` first. Another agent is revising their text at the same
time.

The current picture (`docs/images/recovery.svg`) is mostly text in panels.
The lead designer wants visuals that show something the reader can't get
from text: structure, relationships, before and after, which thing maps to
which. A picture should make one idea obvious at a glance and answer a
question a newcomer actually has.

## Ideas to consider

Choose, improve, or replace these. Three or four strong pictures beat seven
weak ones.

- **What the schema means.** The state of a small concept drawn as sets:
  - `Notes` as a region, split by its classification into stage regions
    (`Draft Notes`, `Published Notes`);
  - a plain subset (`Disclosed Notes`) crossing both stages;
  - a singleton subset (`Pinned Note`) marking at most one member;
  - fields shown on a member;
  - a reference to another concept's member (a parameter).

  This shows the difference between stages, which partition a set, and plain
  subsets, which don't.
- **Written to schema.** The source lines on one side, the schema entities on
  the other, with lines connecting each name to what it became: a field, a
  stage, a type. This shows why both views exist.
- **Fixing indentation.** The state lines drawn as a tree of blocks, before
  and after: the misplaced line's node moving into the block it belongs to.
- **Repairing a line.** The slip, the candidate edits tried in order
  (spelling, a missing word, an extra word), and the first one that reads.
  Beside it, the ambiguous case: two repairs that mean different things, so
  none is applied.
- **Which messages you see.** Many problems found on a few lines, reduced to
  the first error on each line and sorted. Use this only if it really helps.

Every picture must be accurate to the code (`crates/concept/src`). Check
anything it claims by running `concept::read` on the example it shows.

## How they should look

- **Hand-written SVG,** with text as real `<text>` elements:
  - sans-serif: `system-ui, -apple-system, "Segoe UI", Helvetica, Arial,
    sans-serif`;
  - monospace: `ui-monospace, SFMono-Regular, Menlo, Consolas, monospace`.
- **Flat and calm:** neutral grays and one accent (two at most). No
  gradients, shadows, icons, emoji, or decoration. Consistent strokes, small
  radii, even spacing.
- **Short labels:** no title or caption inside the image that repeats the
  section heading, no "Figure 1", and no sentences inside the picture.
- **Size:** about 800–900 px wide, with text no smaller than 13 px.
- **Light and dark:** it must read well on GitHub's light and dark themes.
  Use `@media (prefers-color-scheme: dark)` inside the SVG, or a background
  panel.
- **Check each one yourself:**
  - Render each to PNG with `rsvg-convert` (installed), light and dark, and
    look at it.
  - Fix overlaps, clipping, crowding, and uneven spacing.
  - Validate the XML.

## Rules and done means

- **Where:** work in the worktree
  `/mnt/dev-temporary/sync-engine/worktrees/concept-visuals`. Scratch and
  PNGs go under `/mnt/dev-temporary/sync-engine/scratch/concept-visuals`.
  Builds use `CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/concept-visuals`.
- **What you may change:** only add or replace files in
  `crates/concept/docs/images/`. Don't edit the Markdown; the text is
  changing in parallel. You may replace or delete `recovery.svg` if a better
  picture covers its idea.
- **Don't commit or push.**
- **Report, for each picture:**
  - its file;
  - the section it belongs in;
  - its alt text;
  - the scratch PNG paths (light and dark).
