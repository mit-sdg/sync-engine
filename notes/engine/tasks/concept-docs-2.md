# Task: rewrite the `concept` crate documentation around its ideas

The current docs in `crates/concept/` (README, `docs/how-it-reads.md`,
`docs/reference.md`, three SVGs) are accurate, but the lead designer found
them hard to follow:
- the pipeline and classification pictures show things the names already
  say;
- the depth picture shows internal scores ("Cost 3") before the reader knows
  what problem they solve;
- the text walks through the code's stages instead of building an
  understanding.

Rewrite them.

## Writing rules

Follow [`notes/writing-guide.md`](../../writing-guide.md) strictly; use
standard mode for the README and the explanation, strict mode for the
reference. Before you finish:
- run its two-pass checklist (the cut test and the survivor audit) on every
  paragraph;
- report anything you changed because of it.

Write it yourself. The direction below is a plan, not text to copy; the lead
designer called the wording of an earlier sample AI slop.

## Direction

The README leads with the two ideas that make this crate worth reading
about. The stages come after.

1. **The written concept and the schema are separate.** The written concept
   records where each name appears. The schema records what it means. An
   editor needs the first, a code generator the second.
2. **The reader reports every mistake.** It doesn't stop at the first. It
   repairs small slips (a misspelled keyword, a line indented one level off),
   reports each one, and reads the rest of the file as if the line were right.
   A slip with two repairs that mean different things isn't repaired; the
   line is reported as unreadable.

**Pictures:**
- **The README gets one,** showing idea 2 on a real example: what was written
  (with the slips marked), what the reader reports, and what the schema still
  holds.
- **Delete the three existing pictures.**
- **Add another only if it answers a question a newcomer would ask** and makes
  sense without reading the code. No internal scores, costs, or field paths
  like `sets[0].fields` in any picture.

**`docs/how-it-reads.md`** is ordered by the questions a reader has:
1. How a file is laid out: sections, indentation, comments. Short.
2. How a line is repaired: one edit (a spelling fix, a missing word, an extra
   word), applied only when the result is unambiguous.
3. How indentation is fixed. In plain words: the reader tries nearby depths
   for each line, keeps the arrangement that needs the fewest corrections,
   and reports one error per block of moved lines. Add a small before and
   after example, with no numbers.
4. What the checker catches: names, types, uniqueness, signatures, with one
   short example each.
5. Which diagnostics you see, and in what order.
6. A last section for people changing the crate: the module map, and how the
   depth search ranks placements. The costs may appear here, explained, if
   they help a contributor; nowhere else.

**`docs/reference.md`** stays close to what it is; the lead designer found it
clear. Edit it for the writing rules, and fix it where the rewrite changes
anything it links to.

## The example for idea 2

Use this spec, or one like it with the same two slips, and paste only real
output from `concept::read`:

```text
concept Publishing [Author]

purpose
  Let authors publish notes.

principle
  Ada drafts a note and publishes it.

state
  a set of Notes wiht
    an Author
    a Title
  a Status that is Draft or Published

actions
  publish(Note)
    refuses NotADraft when the note is already published
```

`concept::read` reports:

```text
10:3: error: This line is not a declaration or a `Rule:` line.
  Did you mean `with` instead of `wiht`?
13:1: error: This line is indented 1 level too little.
  Move the indentation 1 level to the right.
```

The schema still holds `Notes` with the fields `author`, `title`, and
`status`, and the stages `Draft Notes` and `Published Notes`.

## Pictures

The same rules as before:
- hand-written SVG with real text, flat, neutral grays and one accent, no
  decoration;
- readable on GitHub's light and dark themes;
- rendered to PNG with `rsvg-convert` and inspected before you finish.

## Rules and done means

- **Where:** work in the worktree
  `/mnt/dev-temporary/sync-engine/worktrees/concept-docs-2`, with
  `CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/concept-docs-2`;
  scratch under `/mnt/dev-temporary/sync-engine/scratch/concept-docs-2`.
- **What you may change:** only `crates/concept/README.md` and
  `crates/concept/docs/`. Don't edit code, `notes/`, or other crates.
- **Accuracy:** check every claim against the code, and paste only real
  output.
- **Don't commit or push.**
- **Check:**
  - every relative link resolves;
  - `cargo test -p concept` passes;
  - `cargo doc -p concept --no-deps` builds.
- **Report:**
  - the files changed;
  - each picture's scratch PNG path (light and dark);
  - what the two-pass checklist made you change.
