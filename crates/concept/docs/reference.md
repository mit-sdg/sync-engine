# `concept` API reference

## `read` and `Reading`

Pass the complete text of one `.concept` file. [`Reading`](../src/lib.rs)
owns its data. Keep the input for original spelling, whitespace and comments.

```rust
pub fn read(source: &str) -> Reading
```

The header determines whether the reader returns a written concept and
a schema. The reader always checks the sections and returns
`diagnostics: Vec<Diagnostic>`.

| Header | `concept: Option<written::Concept>` | `schema: Option<schema::Schema>` |
| --- | --- | --- |
| `concept Publishing [Author]` | `Some` | `Some` |
| `conceptt Publishing [Author]` (repair with an error) | `Some` | `Some` |
| Missing or unreadable, as in `Publishing [Author]` | `None` | `None` |

For [code generation](../README.md#reading-a-concept), require a schema
and no `Severity::Error` diagnostics. Warnings alone allow generation.

Treat a schema with errors as partial. Without an `Archived Notes`
subset, the checker drops `archivedNote` from the fields and keeps it
in the [unique key](../tests/check_uniques.rs).

```text
  a set of Notes with
    a Title
    an Archived Note
    unique archivedNote and title
```

## `written::Concept`

Use the [written types](../src/written.rs) to locate names and text
after repair, before name resolution. In the [README example](../README.md#reading-a-concept),
`Published` keeps its original position even after the reader moves the line.

```text
Name { text: "Published", at: Position { line: 13, column: 29 } }
```

`Name` stores NFC-normalized text. `Text` stores prose or unrecognized
text with its position. `purpose` and `principle` point to their headings.
If either is missing, the reader supplies empty text at column 1 of
the header line. A rule points to `Rule:` and stores the text after it.

| Source | Written representation |
| --- | --- |
| State | `Vec<TopLevel>` holds declarations, rules and unrecognized lines in source order. Each declaration owns its `Member` entries. |
| Block | Each `Member` holds a field, a `UniqueLine`, a rule or an unrecognized line. A field can have members of its own. |
| Unreadable state line | `Unrecognized` at either level holds the line text and any children the reader assigned to it. |
| Actions | `Vec<Signature>`. A missing section and an empty section both give an empty vector. |
| Queries | `None` for an absent section. `Some` holds the signatures of a present section, even if the vector is empty. |

Check `Declaration.members` even when `with` is `false`. Only an explicit
member type sets `singular`.

| Declaration | `Count` | Type words | `singular` | `with` |
| --- | --- | --- | --- | --- |
| `a set of Notes wiht` | `Set` | `Notes` | `None` | `true` after repair |
| `a set of Notes` with indented fields | `Set` | `Notes` | `None` | `false` (`MissingWith`) |
| `a set of People (Person)` | `Set` | `People` | `Some` (`Person`) | `false` |

`Field.name` holds only an explicit name. `FieldKind` records the form.

| Field | `name` | `FieldKind` |
| --- | --- | --- |
| `an Author` | `None` | `Value` with type word `Author` |
| `a publishedAt Time` | `Some` (`publishedAt`) | `Value` with type word `Time` |
| `a set of Tags` | `None` | `Collection` |
| `a Status that is Draft or Published` | `None` | `Classification` |

## `schema::Schema`

Use the [schema types](../src/schema.rs) for resolved names and types.
They carry no source positions. Examples use the
[complete Publishing file](how-it-reads.md#how-is-a-file-laid-out).

### State and ownership

`Set.owner` identifies who supplies member identities. `Set.declared`
records whether the author declared the set.

| Source | Set | `Owner` | `Declared` | `Set.member` |
| --- | --- | --- | --- | --- |
| `a set of Notes with` | `Notes` | `Concept` | `Written` | `Some("Note")` |
| `[Author]` alone | `Authors` | `Parameter` | `Implicit` | `Some("Author")` |
| `[Author]` plus `a set of Authors` | `Authors` | `Parameter` | `Written` | `Some("Author")` |

The checker uses the explicit singular for `Set.member` or removes a
final `s` from the set name. If neither applies, `Set.member` is `None`.

| Schema entry | Contents and order |
| --- | --- |
| `sets` | Top-level sets and seqs in declaration order, then implicit sets in parameter order. `written::Collection` distinguishes sets from seqs. |
| `singletons` | One-word singleton declarations. `a Profile` requires one instance (`SingletonCount::Exactly`). `an optional Profile` allows absence (`AtMost`). |
| `subsets` | Base set and qualifier for each subset. `SubsetKind` distinguishes a plain set or seq, a singleton slot and a classification stage. |
| `classifications` | One `ClassificationType` per bound type name. Distinct values follow the first definition's order. |
| `value_types` | Distinct opaque types in order of first retained use (`Title`, then `Time`). The checker visits set and seq blocks, singletons and subsets in that order, then signatures in source order. |
| `rules` | Rule strings in source order across blocks. The written concept retains their nesting. The checker skips rules under unrecognized lines. |

### Classifications and stages

Each distinct classification value defines a stage of its set.
`SubsetKind::Stage` identifies the classification and the field that
determines membership. Both stages of `Notes` have the same `kind`.

![The set Notes is split into two stages, Draft Notes and Published Notes, so each note is in exactly one. The plain subset Disclosed Notes holds notes from both stages. The singleton subset Pinned Note marks at most one note. One note has the fields author, title and status. Its author is a member of the parameter set Authors. Its status is Published, which puts it in Published Notes.](images/state-as-sets.svg)

```text
Stage { classification: "Status", field: "status" }
```

`Schema.subsets` lists declared subsets in source order, then stages
without declarations in classification and value order.

| Source | First subset | Second subset |
| --- | --- | --- |
| [README](../README.md#reading-a-concept) with `Draft or Published` | `Draft Notes` | `Published Notes` |
| [Complete file](how-it-reads.md#how-is-a-file-laid-out) with a block for `Published Notes` | `Published Notes` | `Draft Notes` |

`Subset.fields` lists only fields from the subset's own block
(`publishedAt` for `Published Notes`). Its keys can also name fields
on the base set.

### Fields and keys

Use `schema::Field` for the resolved name and `Type`. For an unnamed
field the checker joins the type words and lowercases the first letter.

| Field | Name | `Type` |
| --- | --- | --- |
| `an Author` | `author` | `Member { set: "Authors" }` |
| `a Title` | `title` | `Value("Title")` |
| `a Status that is Draft or Published` | `status` | `Classification("Status")` |
| `a Draft Note` | `draftNote` | `SubsetMember { set: "Notes", qualifier: "Draft" }` |

`Unique.fields` lists the names in a key. The checker puts keys from
field modifiers before keys from `unique` lines.

```text
    unique author and title
    an Author
    a Title
    a unique Slug
```

```text
[Unique { fields: ["slug"] }, Unique { fields: ["author", "title"] }]
```

`Type::Collection` contains the element type. Collection fields cannot
be optional or unique. Seq fields have no nested fields or keys.

In a set field, nested fields describe each owner–element pair. Keys
apply within one owner. Two notes can reuse a label.

```text
  a set of Notes with
    a set of Tags with
      a Label
      unique label
```

## Signatures

Use `written::Signature` to distinguish an omitted output clause from
an empty one. Use `schema::Action` and `schema::Query` for checked parts.

| Source | `Signature.outputs` | Schema and diagnostics |
| --- | --- | --- |
| Action `publish(Note)` | `None` | Empty output vector |
| Action `publish(Note) : ()` | `Some(Outputs)` with no parts | Empty output vector and `EmptyActionOutputs` |
| Query `latest(Author)` | `None` | No query and `QueryNeedsOutputs` |

The written signature keeps refusals and prose in separate vectors.
The checker keeps valid action refusal codes and any condition text.
It does no semantic checking of behavior prose or conditions.

| Refusal | `when` in `schema::Refusal` |
| --- | --- |
| `refuses NotADraft` | `None` |
| `refuses NotADraft when the note is already published` | `Some("the note is already published")` |

Queries cannot refuse. Each query requires an output. The checker
omits queries with no usable outputs. An absent `queries` section
gives an empty `Schema.queries` vector.

Each input or output is a `schema::Part`. Set and seq parts require a
name. The checker derives other missing names as it does for fields.
`Part.ty` describes one value.

| Input | `Part.name` | `Part.count` | `Part.ty` |
| --- | --- | --- | --- |
| `Note` | `note` | `One` | `Member { set: "Notes" }` |
| `notes: set of Note` | `notes` | `Set` | `Member { set: "Notes" }` |

In a [query](../../../notes/spec/02-actions-and-queries.md), `Query.shape`
counts rows. Each output part's `count` applies within a row.

| Signature | `written::QueryShape` | Output `written::Count` |
| --- | --- | --- |
| `latest(Author) : optional (Note)` | `Optional` (zero or one row) | `One` |
| `pinned(Author) : (optional Note)` | `One` (one row) | `Optional` (zero or one note) |
| `published(Author) : many (Note)` | `Many` (zero or more rows) | `One` |

## `Diagnostic` and `Kind`

Match on the stable [`Kind`](../src/report/diagnostic.rs) to identify
the problem. Message wording can change. `concept::Diagnostic` aliases
[`source::Diagnostic<Kind>`](../../source/src/diagnostic.rs).

| Change to Publishing | `Kind` | `Severity` |
| --- | --- | --- |
| Write `wiht` on line 10 | `UnrecognizedLine` | `Error` |
| Write `an optional Title` on line 12 (warning on the key at line 14) | `OptionalUniqueField` | `Warning` |

`Display` prints the position, severity and message, then any hint on
a new line indented two spaces.

```text
10:3: error: This line is not a declaration or a `Rule:` line.
  Did you mean `with` instead of `wiht`?
```

`Diagnostic.at` and positions in `written` use `concept::Position`.
Lines and columns start at 1. Columns count Unicode scalar values in the
original line, including indentation. The reader skips an initial byte
order mark. Normalization can change a name's length. Use the input
to determine the source span.

The reader returns diagnostics in position order. See
[diagnostic selection](how-it-reads.md#which-diagnostics-appear-and-in-what-order)
for errors that suppress warnings and the `Kind::MissingSection` exception.
