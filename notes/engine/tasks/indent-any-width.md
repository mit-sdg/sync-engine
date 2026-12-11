# Task: indentation of any width, or tabs

Decided by the lead designer: a level of indentation is any number of
spaces, or one tab. The first indented syntax line in a file sets it, and it
stays the same throughout the file. Today a level must be two or four
spaces, and tabs are an error.

The fixed level size stays, because recovery depends on it. The reader
measures each line's depth in levels, which is what lets it say "indented 1
level too little" and move a line to where it belongs. Only the allowed sizes
change.

## The rule

- **A level is either N spaces, for any N ≥ 1, or one tab.**
- **The first indented syntax line sets the level for the whole file:** it is
  one level deep, so its indentation is the level. Prose sections (purpose,
  principle) don't count, as today.
- **Mistakes, each reported once per line as today:**
  - mixing tabs and spaces in one file (report it at the first line that
    differs from the file's choice);
  - indentation that isn't a whole number of levels;
  - a jump of more than one level;
  - whitespace that is neither a space nor a tab (a no-break space, for
    example).
- **Keep the recovery cases working,** in any width:
  - an invalid first indent;
  - state declarations written at the left margin;
  - the rule that a line after an opener ending in `with` is its child.

  The current special case (4 or 8 spaces after `with` count as one level of
  2 or 4) exists only because of the two allowed sizes. Generalize it or
  remove it, and justify the choice with a test.

This lives in the shared `source` crate (`IndentUnit`, `Indentation`), so
`.concept`, `.app`, and `.composition` files all get it. Check all three
readers.

## Tests and messages

- **Every reader** accepts files indented with 1, 3, 4, and 8 spaces, and with
  tabs, and gives the same schema or checked app as the two-space version.
  Take a few real files from `fixtures/` and re-indent them in the tests.
- **Mistakes:** mixed tabs and spaces, partial levels, and jumps, each in a
  space file and a tab file.
- **The recovery tests** (`crates/concept/tests/mistakes.rs`,
  `state_structure.rs`, the layout tests) still pass. Add cases in other
  widths where the old ones assumed two or four.
- **Messages** stay in `report/messages`. Update wording that says "two or four
  spaces" or calls tabs an error. Refresh snapshots with
  `UPDATE_EXPECTED=1 cargo test -p concept --test messages` (and the `app` and
  `composition` equivalents), and review the diff.

## Rules and done means

- **Follow:** `AGENTS.md` and `notes/engine/code-guidelines.md`. No new
  dependencies, no legacy code.
- **Don't** commit, push, or edit `notes/` or `crates/concept/docs/`.
- **Report** every place in `notes/` and the crate READMEs that states the old
  rule, so the lead can update them.
- **Checks:** workspace tests twice, clippy with `-D warnings`, `fmt --check`,
  docs.
- **Report:** what changed in `source` and each reader, the special case's
  fate, net lines, and the message changes.
