# Error recovery

## Priority

The reader aims to report every mistake, read valid files correctly, and
keep the recovery rules easy to understand. One message per mistake is the
aim. A mistake can also cause messages on other lines. A clear repair keeps
the schema useful to editors.

`concept::read` returns the written concept, its recovered schema, and
diagnostics in source order. The written concept and schema are optional.
The schema can be present even when the file has errors.

## Line repair

The layout reader recognizes sections and reports invalid indentation
characters and widths. A state declaration pulled to column one stays in
`state` when the layout reader recognizes its opening words. The state
reader can then place it back in its block.

The state reader tries to join wrapped classifications before repairing
individual lines. It takes the longest eligible prefix that parses as a
complete classification and keeps each word's source position. A line
that parses as a member on its own ends the wrap search. A continuation
can start at the opener's depth and receive its own indentation diagnostic.

When a state line fails to parse, the reader tries one edit at its
written depth, in this order.

1. Fix a keyword one edit away or in the wrong case, or change the first
   letter of a name's case.
2. Insert a missing keyword, such as `of`, `or`, or `and`, or supply a
   missing parenthesis around an explicit singular.
3. Remove one word.

The first rank with a parse determines the repair. If the parses at that
rank agree on the meaning, the reader uses that form and reports the edit
as a hint. Otherwise the line stays unrecognized. For example, the spelling
repair in `a set of Notes wiht` preserves the block opener.

## Block structure

The state reader uses the parsed forms to place lines. A declaration fits
directly under `state`. A member fits inside a block, and `unique` needs a
collection's block. A declaration or set field can take a block. An
unrecognized line can retain children that were written deeper, which
lets the checker inspect those children for independent mistakes.

The search ranks placements by cost, then by the number of moved lines,
then by their total distance. A run is consecutive significant lines
moved by the same number of levels.

| Correction | Cost |
| --- | ---: |
| Move a run of lines | 1 |
| Move a run starting with an opener whose next line is deeper as written | 2 |
| Move a run whose first line already has an indentation diagnostic | 0 |
| Leave an opener empty or give a block to a line missing `with` | 1 |
| Put a form in the wrong position or a `unique` in the wrong scope | 2 |

A moved run reports its indentation at the first line, unless the layout
reader already reported it there. Moving an intact block costs more
because the opener and its children give evidence for its placement.
A declaration missing `with` can keep its children and receive
`MissingWith`. A `seq` field with a block receives `SeqFieldBlock` and
keeps the block available for checking.

The search keeps the best prefix for each stack of enclosing block kinds.
It usually tries depths within two levels of the written depth. If the
window contains no legal depth, it uses the deepest legal placement from
the best prefix.

## Names and diagnostics

The checker resolves the recovered tree. It indexes concept-wide names,
qualifiers by set, and fields by block. A repair changes the declaration
or reference at its source line. Lookups use the resulting names. A
declaration that cannot bind may leave a later reference unresolved.
The checker still checks classification lists in unread blocks for
independent mistakes.

The `core` modules read layout, grammar, and blocks, then check names and
types. `recover` supplies line edits and state placement. `report` turns
problems into diagnostics with a stable kind, severity, wording, and hints.
On each line it keeps the first indentation error and the first content
error, and suppresses warnings on those lines. A missing section can share the header location with other
diagnostics. The report sorts the result by source position.

## Recovery tests

The mistakes test reads real concept text with mutations in state lines
and signatures. It checks that each tested error is reported at a
plausible location, that clear repairs preserve the schema, and that
independent mistakes in tested pairs are still visible. It also checks that
the pertinent written lines survive recovery.

Short generated blocks compare the search rank with exhaustive placement
within the two-level window.
