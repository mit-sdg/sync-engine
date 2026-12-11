# Task: documentation for the `concept` crate

The `concept` crate reads a `.concept` file and returns what was written, the
checked schema, and diagnostics. The lead designer wants it documented so a
developer new to the repository understands both how to use it and how it
works inside, at the level of the system: its stages, what each one decides,
and the edge cases it handles.

## What to write

All of it lives in `crates/concept/`:

1. **`README.md`, rewritten.** What the crate does, a short example, a picture
   of how a file is read, and where to go next. Keep it short enough to read in
   a few minutes. It's the front door, not the whole house.
2. **`docs/how-it-reads.md`.** The explanation, one stage at a time, in the
   order the code runs. For each stage:
   - what it receives;
   - what it decides;
   - what it hands on;
   - the edge cases that matter.

   Cover at least:
   - lines and comments;
   - sections and indentation;
   - the header;
   - state: wrapped classifications, the two parses of each line, the
     one-edit repair, choosing depths;
   - signatures and behavior lines;
   - the check passes in their order;
   - how problems become diagnostics.
3. **`docs/reference.md`.** The public surface: `read`, `Reading`, the
   `written` and `schema` types and how they relate, `Diagnostic` and `Kind`.
   Write what rustdoc can't show well, such as how the types fit together and
   which fields are set when. Don't copy every field by hand where rustdoc
   already says it.
4. **Pictures:** SVG files in `docs/images/`, shown in the README and the docs
   as images (`![…](docs/images/….svg)`).
   - **Which:** at least the reading pipeline and how state lines get their
     depth. Add others where a picture explains something better than prose.
   - **What a good one is:** a picture earns its place by making one idea
     obvious at a glance.

The design notes in `notes/` explain the language and why it's designed this
way (`notes/spec/`, `notes/ssf/`, `notes/engine/01-parsing.md`,
`02-checking.md`, `03-recovery.md`). Link to them for that; don't repeat them.
The crate docs explain the crate.

## How it should read

- **Audience:** a developer new to the repository, reading top to bottom.
  The docs are one explanation, with transitions that carry the reader from one
  stage to the next, not a stack of disconnected bullet lists.
- **Sentences:** one idea per sentence; no overloaded sentences.
- **Technical words:** use the right term instead of a roundabout description,
  with a short gloss the first time when it helps.
  - "It reads no files and prints nothing, so the same text always gives the
    same result" should be "It is deterministic and does no I/O."
  - Likewise "Unicode NFC normalization", "dynamic programming", and
    "edit distance".
- **Tense and framing:** present tense, the current state only: no history, no
  "used to", no plans. Use SSF's words (set, seq, field, subset,
  classification, stage, singleton, parameter, refusal).
- **Lists and tables** where the content really is a list or a table; prose
  everywhere else.
- **No LLM smells:**
  - **Formatting:** no emoji; no "Overview", "Introduction", "Conclusion",
    "Key takeaways", or "TL;DR" headings; no bold scattered through sentences;
    no em-dash chains.
  - **Words:** no "let's", "dive into", "delve", "under the hood", "seamless",
    "robust", "powerful", "leverage", "it's worth noting", or "in a nutshell".
  - **Moves:** no rhetorical questions, no openers like "This document
    describes…", and no closing summaries that repeat the page.
  - **Headings** are plain nouns or short phrases.

## How the pictures should look

- **Hand-written SVG,** with text as real `<text>` elements:
  - sans-serif: `system-ui, -apple-system, "Segoe UI", Helvetica, Arial,
    sans-serif`;
  - monospace for code: `ui-monospace, SFMono-Regular, Menlo, Consolas,
    monospace`.
- **Calm and flat:** neutral grays and one accent color (two at most). No
  gradients, shadows, icons, emoji, clip art, or decoration. Consistent stroke
  widths, small corner radii, even spacing, simple arrows.
- **No title or caption inside the image** that repeats the heading above it,
  and no "Figure 1".
- **Size:** laid out for about 800–900 px wide, with text no smaller than
  13 px at that width.
- **Light and dark:** it must read well on both of GitHub's themes. Either give
  each image its own light background panel, or switch colors with
  `@media (prefers-color-scheme: dark)` inside the SVG. Check both.
- **Check them yourself:**
  - Validate the XML.
  - Render each one to PNG with `rsvg-convert` (installed) and look at it. Fix
    overlaps, clipping, crowded labels, and uneven spacing before you're done.
  - Keep the PNGs out of the repository (scratch only).

## Accuracy

- **Check every claim against the code:** `crates/concept/src`, the `source`
  crate, `concept.pest`, and `tests/`.
- **Examples are real:** every example in the docs, including diagnostic
  output, comes from running `concept::read` (through a test or a scratch
  program). Paste real output.
- **Describe only what exists.** If you find a mismatch between the code and
  its doc comments or the existing README, say so in your report; don't
  change the code.

## Rules and done means

- **Where:** work in the git worktree
  `/mnt/dev-temporary/sync-engine/worktrees/concept-docs`, with
  `CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/concept-docs`;
  scratch under `/mnt/dev-temporary/sync-engine/scratch/concept-docs`.
- **What you may change:** only files under `crates/concept/` that are
  documentation (`README.md`, `docs/`). Don't edit code, `notes/`, or other
  crates.
- **Don't commit or push.**
- **Check:**
  - every relative link resolves;
  - `cargo test -p concept` still passes;
  - `cargo doc -p concept --no-deps` builds.
- **Report:**
  - the files written;
  - each picture with its scratch PNG path, so the lead can look at it;
  - any code or doc-comment mismatches you found.
