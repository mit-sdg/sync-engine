# Parsing `.concept` files

`concept::read` takes text and returns the written concept, its checked
schema, and diagnostics. A hand-written layout reader finds sections and
indentation. A pest grammar describes the line forms. This division keeps
indentation decisions out of the grammar and keeps the line forms in one
readable file. [Checking a concept](02-checking.md) explains how the reader
resolves names after parsing.

## Layout

The layout reader skips one leading byte-order mark and finds the header and
sections. The first nonblank, noncomment line is read at the left margin.
If it is indented, the reader reports it at that line. A section heading
there, even one the reader can repair, is read as a section in a file
missing its header.

The sections are `purpose`, `principle`, `state`, `actions`, and optional
`queries`, in that order. A heading one edit from a known heading is reported
and read as that section. An unknown heading's body is skipped. Some
left-margin lines, such as a state declaration or an action signature,
are recognized as body lines with missing indentation. Repeated prose
sections share a body. State and behavior sections are read occurrence by
occurrence, so a block ends at a heading.

The indentation unit is any number of ASCII spaces or one tab, the same
throughout the file. Normally the first significant indented line sets the
unit; mixing tabs and spaces is an error. The reader can infer it from a
following line when the first indent is invalid or a state line is missing
its indent. Blank and comment-only state lines do not affect indentation.
Purpose and principle are prose. The reader joins their lines into
paragraphs and preserves paragraph breaks.

`--` starts a comment in parsed text. Inside a purpose or principle paragraph,
an indented behavior prose line, or text after `Rule:`, it can be part of the
prose. A standalone comment at the left margin is skipped.

## Line forms and blocks

`core/concept.pest` covers the header, state declarations, fields,
classifications, uniqueness lines, rules, signatures, and behavior lines.
`core/grammar.rs` converts pest's parse tree into the reader's own types.
The grammar matches whole keywords and accepts the field modifiers once each
in the order `optional unique`. Lists of two or more names end with `or` in a
classification and `and` in a uniqueness line.

A classification can continue onto indented lines. The reader takes the
longest prefix that parses as a classification, stopping before a separate
member line. Each name keeps its original position. The reader can recover a
misaligned continuation and reports its indentation where needed.

The state reader uses line forms and indentation together to build blocks.
A declaration or set field takes a block with `with`. A broken line can be
read provisionally with one small edit when the repair is unambiguous.
Unrecognized lines retain their text and children. The behavior reader
groups each action or query signature with its indented prose and refusal
lines. [Error recovery](03-recovery.md) describes line repair and block
placement.

The reader continues through the sections when the header is missing or
unreadable. It checks the partial reading for diagnostics, then returns
neither a written concept nor a schema. Diagnostics use stable kinds and
the wording in `report/messages`.

## Unicode

Names are normalized to NFC as they are read. Combining marks are allowed,
so `É` written as one character and `E` with a combining accent name the same
thing. Positions count characters in the source as written.

Derived names use Unicode's locale-independent lowercasing for the first
letter of the first word. An author can write a name explicitly when this
differs from their language's casing rules, as with `I` and `ı` in
Azerbaijani.

## Editor support

An editor can call `concept::read` for live checking. A tree-sitter grammar for
highlighting is a separate possibility. It would need to recognize
indentation and should be checked against the same concept examples.
