# `concept` API reference

`concept::read` checks the text of one file. Use the result to locate
source text, inspect the data and operations a concept defines, or
report problems to the author.

## Publishing

All line numbers refer to this [Publishing file](../README.md#publishing)
unless a variant supplies replacement lines.

```text
concept Publishing [Author]

purpose
  Let authors publish notes.

principle
  Ada drafts a note -- only she can see it. She publishes it for everyone.

state
  a set of Notes with
    an Author
    a Title
    a Status that is Draft or Published
    unique author and title

actions
  publish(Note)
    refuses NotADraft when the note is already published
    Set the status to Published.

queries
  published(Author) : many (Note)
    Return the author's published notes.
```

## `read` and `Reading`

Pass the complete file as a string. The reader does no I/O. Its
return value, [`Reading`](../src/lib.rs), owns its data. Keep the input
if you need original spelling, whitespace or comments.

```rust
pub fn read(source: &str) -> Reading
```

The reader returns errors and warnings as *diagnostics* in
`Reading.diagnostics`, a `Vec<Diagnostic>`. Each diagnostic has a
`Kind` that identifies the problem and a `Severity` of `Error` or
`Warning`.

A *repair* is a change the reader assumes without changing the input.
The *written concept* records the structure after repairs, with original
source positions. The *schema* describes the fields and operations after
the reader resolves names and types.

The header names the concept and lists any parameters (types the app
supplies) in brackets. The reader returns both structures if it recognizes
the header as written or after a repair.

`Reading.concept` holds an `Option<written::Concept>` and `Reading.schema`
holds an `Option<schema::Schema>`. Check these fields to tell whether
the reader recovered the header. As the two `MalformedHeader` rows
show, the diagnostic kind alone cannot tell you.

| Header | `Reading.concept` | `Reading.schema` | Header diagnostic |
| --- | --- | --- | --- |
| `concept Publishing [Author]` | `Some` | `Some` | None |
| `conceptt Publishing [Author]` | `Some` | `Some` | `MalformedHeader`, reader repairs `conceptt` |
| `Publishing [Author]` | `None` | `None` | `MalformedHeader`, no repair |
| File starts with `purpose` | `None` | `None` | `MissingHeader` |

The reader checks the sections even when both fields are `None`.
For [code generation](../README.md#reading-a-concept), require `Some`
for the schema and no `Severity::Error` diagnostics. Warnings alone
allow generation. A schema with errors can be [partial](#partial-schemas).

## `written::Concept`

Use the [written types](../src/written.rs) to find names and text in
the input. A `Name` stores a name in Unicode normalization form C (NFC).
Its `at` field gives the original [position](#positions).

In [Two mistakes](../README.md#two-mistakes), the reader repairs the
spelling of `with` and the indentation of `a Status` in lines 9 through 14.

```text
state
  a set of Notes wiht
    an Author
    a Title
  a Status that is Draft or Published
    unique author and title
```

The reader groups `a Status` with `a Title`. In Publishing, `Published`
starts at column 31. In *Two mistakes*, its `Name` keeps column 29
despite the indentation repair.

```text
Name { text: "Published", at: Position { line: 13, column: 29 } }
```

`Text` stores prose or unrecognized text with a position. For a rule,
`Text.at` locates the opening `Rule:` and `Text.text` holds the prose
after it.

### Sections

`Concept.name` holds the concept's `Name`. `Concept.parameters` holds a
`Vec<Name>` in header order. A declaration introduces data directly
under `state`. The lines indented beneath it form a block. A signature
names an action or query and lists its inputs and any outputs.

The reader reports `MissingSection` for each absent section except
`queries`. A heading with no entries gives an empty string for prose
or an empty vector for a list. The table shows which fields distinguish
an empty section from an absent one.

| `Concept` field | Present section | Absent section |
| --- | --- | --- |
| `purpose` and `principle` | Each holds a `Text`. `Text.at` points to the heading. `Text.text` holds the prose or an empty string. | Empty string in `Text.text`. `Text.at` points to column 1 of the header line. |
| `state` | A `Vec<TopLevel>` of declarations, rules and unrecognized lines in source order. | Empty vector. |
| `actions` | A `Vec<Signature>`. | Empty vector. |
| `queries` | `Some` holding a `Vec<Signature>`, even when empty. | `None`. |

### Declarations and fields

`Declaration.count` uses `written::Count` to record whether the
declaration allows one instance, an optional instance, a set or a
sequence. `Declaration.words` holds the capitalized words naming the data.
Parentheses after a set name give the type of one member explicitly.
Only that form sets `Declaration.singular`.

`Declaration.with` records whether the reader found `with` after any
repair. `Declaration.members` holds the block entries, even when the
reader reports a missing `with`. These variants of line 10 keep the
indented lines below it.

| Line 10 | `count` | `words` (text) | `singular` | `with` |
| --- | --- | --- | --- | --- |
| `a set of Notes wiht` | `Set` | `Notes` | `None` | `true` after repair |
| `a set of Notes` | `Set` | `Notes` | `None` | `false` (`MissingWith`) |
| `a set of Notes (Note) with` | `Set` | `Notes` | `Some` (`Note`) | `true` |

A field describes one fact about a member of a set. A key names fields
whose values must be unique together. Each block entry (`Member`) holds
a field, a key on its own line (`UniqueLine`), a rule or an unrecognized
line. Fields can have blocks too. `TopLevel::Unrecognized` and
`Member::Unrecognized` keep the text and any entries nested under it.

`Field.name` holds only an explicit field name. A *type word* is a
capitalized name such as `Author`. The `FieldKind` in `Field.kind`
distinguishes single values, collections (sets or sequences) and
classifications (fields with a list of possible values). These lines
show how the reader separates field names from type words.

| Field in the `Notes` block | `Field.name` | `Field.kind` |
| --- | --- | --- |
| `an Author` | `None` | `Value` with type word `Author` |
| `a publishedAt Time` | `Some` (`publishedAt`) | `Value` with type word `Time` |
| `a set of Tags` | `None` | `Collection` |
| `a Status that is Draft or Published` | `None` | `Classification` |

## `schema::Schema`

Use the [schema types](../src/schema.rs) for resolved names and types.
They carry no source positions. `Schema.concept` holds the concept name.
`Schema.parameters` holds distinct parameter names in header order.

### Sets and ownership

`Set.owner` says who supplies member identities. `Owner::Concept` means
the concept creates them. `Owner::Parameter` means the app supplies them
through a parameter. `Set.declared` records whether `state` contains a
declaration (`Declared::Written`) or the reader added the set for a
parameter (`Declared::Implicit`).

`Set.member` names the type of one member. The reader uses the name in
parentheses if present. Otherwise it removes a final `s` from the set
name. If neither applies, it reports `MissingSetSingular` and leaves
`Set.member` as `None`.

Declaring `Authors` in `state` changes `Set.declared`. The last two
rows show why `Set.owner` stays the same.

| Source | `Set.name` | `Set.owner` | `Set.declared` | `Set.member` |
| --- | --- | --- | --- | --- |
| `a set of Notes with` | `Notes` | `Concept` | `Written` | `Some("Note")` |
| `[Author]` alone | `Authors` | `Parameter` | `Implicit` | `Some("Author")` |
| `[Author]` plus `a set of Authors` | `Authors` | `Parameter` | `Written` | `Some("Author")` |

### State entries and order

A sequence (`seq`) is an ordered collection. A *singleton* holds one
instance for the whole concept, or at most one if optional. For example,
*Shared profile* adds `an optional Profile` directly under
`state` for one publisher profile shared by all notes.

A *subset* selects members of an existing set, its base set. A *stage*
is a subset whose membership follows from a classification value.

A *value type* names a value whose Rust representation the concept
implementation supplies. In Publishing, `Title` is a value type. The
reader records each value type once, at its first use in an entry it
keeps. It visits set and sequence blocks first, then singletons, then
subsets. Finally it visits signatures in source order.

Use these `Schema` fields to enumerate state entries in the order the
reader returns them.

| Field | Contents and order |
| --- | --- |
| `sets` | Top-level sets and sequences in declaration order, then implicit sets in parameter order. `Set.collection` uses `written::Collection` to distinguish `Set` from `Seq`. |
| `singletons` | Singletons in declaration order. `a Profile` gives `SingletonCount::Exactly`. `an optional Profile` gives `SingletonCount::AtMost`. |
| `subsets` | Declared subsets in source order, then stages without declarations in classification and value order. |
| `classifications` | One `ClassificationType` per type name, with distinct values in the order of the first definition. |
| `value_types` | Distinct value types in the visit order above. Publishing has only `Title`. |
| `rules` | Rule strings in source order across blocks. The reader skips rules under unrecognized lines. The written concept retains the nesting. |

### Subsets and stages

A `Subset` identifies its base set in `set` and the word that selects
members in `qualifier`. For `Published Notes` those names are `Notes`
and `Published`. `Subset.kind` records how membership works.

Each distinct value of `Status` defines a stage of `Notes`. Both stages
have this `SubsetKind::Stage` value because the same field determines
membership in both.

```text
Stage { classification: "Status", field: "status" }
```

In *Publication time*, this declaration follows the `Notes` block.
It adds a field to the existing stage.

```text
  a set of Published Notes with
    a publishedAt Time
```

`Subset.fields` lists only fields from the subset's block, here
`publishedAt`. A subset's keys can also name fields of the base set.
The reader visits `Title` in `Notes` before `Time` in `Published Notes`.

The declaration changes the order in `Schema.subsets` because the
reader lists declared subsets first.

| File | First subset | Second subset |
| --- | --- | --- |
| Publishing | `Draft Notes` | `Published Notes` |
| Publication time | `Published Notes` | `Draft Notes` |

In *Disclosure and pinning*, these declarations follow the `Notes`
block. The first stores membership in a collection (`SubsetKind::Plain`).
The second selects at most one existing note (`SubsetKind::Singleton`).

```text
  a set of Disclosed Notes
  an optional Pinned Note
```

The picture shows why disclosure and pinning are independent of status.
Each dot in `Notes` represents one note. The dashed outline includes
notes from both stages. The circle marks the pinned note. In the detail
box, `Title` names a type and `Published` is the example note's status
value. The link identifies its author.

![Disclosure and pinning. Each note is either Draft or Published. Disclosed Notes contains one of each. A different published note is pinned.](images/state-as-sets.svg)

### Fields and keys

A `schema::Field` has a resolved `name`, a type (`ty`) and an `optional`
flag. For an unnamed field the reader joins the type words and lowercases
the first letter. A reference identifies a set member. Adding a qualifier
restricts the reference to a subset.

These fields show how the reader distinguishes values and references
in the `Notes` block. The last row adds a reference to a draft.

| Field | `Field.name` | `Field.ty` |
| --- | --- | --- |
| `an Author` | `author` | `Member { set: "Authors" }` |
| `a Title` | `title` | `Value("Title")` |
| `a Status that is Draft or Published` | `status` | `Classification("Status")` |
| `a Draft Note` | `draftNote` | `SubsetMember { set: "Notes", qualifier: "Draft" }` |

`Unique.fields` lists the names in one key. On a field, the modifier
`unique` makes that field a key by itself. A separate `unique` line
can combine fields into a key. In *Unique slug*, these lines replace
the contents of the `Notes` block.

```text
    unique author and title
    an Author
    a Title
    a Status that is Draft or Published
    a unique Slug
```

The reader lists keys from modifiers before keys from separate lines.
This is `Set.uniques` for `Notes` in *Unique slug*.

```text
[Unique { fields: ["slug"] }, Unique { fields: ["author", "title"] }]
```

### Collection fields

A collection field gives each member its own set or sequence.
`Type::Collection` contains the element type. Collection fields cannot
be optional or unique. Sequence fields cannot have nested fields or keys.

In *Tag labels*, this set field replaces line 14. Each note has its own
set of tags. A label describes a tag on a particular note.

```text
    a set of Tags with
      a Label
      unique label
```

The key applies within one note. Two tags on that note cannot share a
label. A different note can reuse the label.

### Partial schemas

An error can leave a key that names a field missing from the schema.
In *Unknown archive*, these lines replace the contents of the `Notes`
block. No subset called `Archived Notes` exists.

```text
    an Archived Note
    a Title
    a Status that is Draft or Published
    unique archivedNote and title
```

The reader indexes field names before it checks their types. It reports
`UnknownSubsetMember` on line 11 and omits `archivedNote` from
`Set.fields`. When it [checks the key](../tests/check_uniques.rs), it
still finds the name in that index. This is `Set.uniques` for `Notes`.

```text
[Unique { fields: ["archivedNote", "title"] }]
```

## Signatures

Use `written::Signature` to distinguish an omitted output clause from
an empty one. The output clause follows the colon. `schema::Action`
and `schema::Query` contain the inputs and outputs the reader kept.

An action can omit its outputs. A query must have at least one output
that passes the [checks on inputs and outputs](#inputs-and-outputs).
These alternatives for lines 17 and 22 show when the reader keeps a
signature with no outputs.

| Signature | `Signature.outputs` | Schema and diagnostic kind |
| --- | --- | --- |
| Action `publish(Note)` | `None` | Empty output vector |
| Action `publish(Note) : ()` | `Some(Outputs)` with no parts | Empty output vector and `EmptyActionOutputs` |
| Query `published(Author)` | `None` | No query and `QueryNeedsOutputs` |

### Inputs and outputs

Each checked input or output is a `schema::Part`. Its `count` says how
many values it holds. Its `ty` describes one value. A part needs one
capitalized type word, such as `Note`. Set and sequence parts require
a name. The reader derives other missing names as it does for fields.

These alternative inputs to `publish` have different counts and the
same element type.

| Input | `Part.name` | `Part.count` | `Part.ty` |
| --- | --- | --- | --- |
| `Note` | `note` | `One` | `Member { set: "Notes" }` |
| `notes: set of Note` | `notes` | `Set` | `Member { set: "Notes" }` |

The reader drops a part if it cannot resolve its type, if a collection
lacks a name or if the name repeats within the input or output list.
It omits a query if no output remains. In *Draft output*, the only
output names a subset. The reader reports `SubsetPartType` and omits
the query.

```text
  published(Author) : many (Draft Note)
```

An absent `queries` section gives an empty `Schema.queries` vector.

### Query rows

In a [query](../../../notes/spec/02-actions-and-queries.md), `Query.shape`
counts rows. Each output part's `count` applies within a row. These
alternatives for line 22 show the effect of placing `optional` outside
or inside the parentheses.

| Signature | `Query.shape` (`written::QueryShape`) | Output `Part.count` (`written::Count`) |
| --- | --- | --- |
| `latest(Author) : optional (Note)` | `Optional` (zero or one row) | `One` |
| `pinned(Author) : (optional Note)` | `One` (one row) | `Optional` (zero or one note) |
| `published(Author) : many (Note)` | `Many` (zero or more rows) | `One` |

### Refusals and behavior

A refusal names a reason an action may fail. The reader checks that
the code after `refuses` starts with an uppercase letter and is unique
within the action. Queries cannot refuse.

The written signature keeps refusals and prose in separate vectors.
The schema keeps valid action refusal codes and any condition text.
The reader does not evaluate behavior or conditions. These alternatives
for line 18 show how the reader records an optional condition.

| Refusal | `schema::Refusal.when` |
| --- | --- |
| `refuses NotADraft` | `None` |
| `refuses NotADraft when the note is already published` | `Some("the note is already published")` |

## `Diagnostic` and `Kind`

Match on the stable [`Kind`](../src/report/diagnostic.rs) to identify
a problem. Message wording can change. `concept::Diagnostic` aliases
[`source::Diagnostic<Kind>`](../../source/src/diagnostic.rs).

A diagnostic can point to a different line from the one you changed.
These variants show the difference between a syntax error and a warning
about how a key uses a field.

| Variant | Change to Publishing | `Diagnostic.at` | `Kind` | `Severity` |
| --- | --- | --- | --- | --- |
| Misspelled with | Line 10 reads `a set of Notes wiht` | 10:3 | `UnrecognizedLine` | `Error` |
| Optional title | Line 12 reads `an optional Title` | 14:23, at `title` in `unique author and title` | `OptionalUniqueField` | `Warning` |

`Display` prints the position, severity and message, then any hint on
a new line indented two spaces. The error in *Misspelled with* includes
a hint.

```text
10:3: error: This line is not a declaration or a `Rule:` line.
  Did you mean `with` instead of `wiht`?
```

For *Optional title* it prints the warning on the key.

```text
14:23: warning: The field `title` is optional. Members without it never collide under this `unique` line.
```

For each input line the reader keeps the first indentation error and
the first content error it finds. Either suppresses all warnings on that
line. The reader keeps all warnings on other lines. It reports each
`Kind::MissingSection` separately at the header. These errors neither
count toward the limit nor suppress warnings.

The reader sorts the diagnostics by line and column after selection.
In [Mixed author](how-it-reads.md#which-diagnostics-appear-and-in-what-order),
line 11 begins with two tabs followed by `an author`. The reader returns
`MixedIndentation` at 11:1 and `UnrecognizedLine` at 11:3.

### Positions

Use `concept::Position` to locate a diagnostic or a written entry.
Lines and columns start at 1. Columns count Unicode scalar values in
the original line, including indentation. The reader skips an initial
byte order mark. Normalization can change a name's length. Use the
input to determine the source span.
