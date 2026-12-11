# `concept` API reference

## `read` and `Reading`

```rust
pub fn read(source: &str) -> Reading
```

Pass the complete text of one `.concept` file. [`Reading`](../src/lib.rs)
owns its data. Keep the input if you need the original spelling,
whitespace or comments.

| Header | `concept: Option<written::Concept>` | `schema: Option<schema::Schema>` |
| --- | --- | --- |
| Readable, including after repair | `Some` | `Some` |
| Missing or unreadable | `None` | `None` |

`Reading.diagnostics` is a `Vec<Diagnostic>` in both cases. The reader
reports an error for a repaired header. It checks the sections even
when the header is missing or unreadable.

For code generation, require a schema and no `Severity::Error` diagnostics.
Warnings alone do not block code generation.

Treat a schema with errors as partial. A [unique key](../tests/check_uniques.rs)
can name a field the checker omitted because it could not resolve the type.

## `written::Concept`

The [written types](../src/written.rs) describe the source after repair
and before name resolution. In [Publishing](../README.md#reading-a-concept),
the reader repairs `wiht` and sets `Declaration.with` to `true`.

`Name` pairs an NFC-normalized string with its source position. `Text`
pairs prose or unrecognized text with a position. `purpose` and `principle`
point to their headings. If either is missing, the reader supplies
empty text at column 1 of the header line. A rule points to `Rule:`
and stores the text after it.

| Source | Written representation |
| --- | --- |
| State | `Vec<TopLevel>` holds declarations, rules and unrecognized lines in source order. Each declaration owns its `Member` entries. |
| Block | Each `Member` holds a field, a `UniqueLine`, a rule or an unrecognized line. A field can have members of its own. |
| Unreadable state line | `Unrecognized` at either level holds the line text and any children the reader assigned to it. |
| Actions | `Vec<Signature>`. A missing section and an empty section both give an empty vector. |
| Queries | `None` for an absent section. `Some` holds the signatures of a present section, even if the vector is empty. |

`Declaration` stores its `Count` and type words separately. Its `singular`
records only an explicit member type. If the author omits `with`,
`members` can be nonempty even when `Declaration.with` is `false`.

`Field` stores the optional written name separately from `FieldKind`.
The variants are `Value`, `Collection` and `Classification`. In Publishing,
`an Author` and `a Title` both use `Value`, which holds the type words.

## `schema::Schema`

The [schema types](../src/schema.rs) use resolved names without positions.
In Publishing, `author` refers to a member of `Authors`. The checker
supplies that set for the parameter `Author`. The `title` field holds an
opaque value of type `Title`.

### State and ownership

| Schema entry | Meaning |
| --- | --- |
| `sets` | Top-level sets and seqs in declaration order, then implicit sets in parameter order. `written::Collection` distinguishes sets from seqs. |
| `singletons` | One-word singleton declarations. `SingletonCount::Exactly` requires one instance and `AtMost` allows absence. |
| `subsets` | Each entry names its base set and qualifier. `SubsetKind` distinguishes a plain set or seq, a singleton slot and a classification stage. |
| `classifications` | One `ClassificationType` per bound type name. Its distinct values follow the first definition's order. |
| `value_types` | Distinct opaque type names in order of first retained use. The checker visits set and seq blocks, singletons and subsets in that order. It then checks signatures in source order. |
| `rules` | Rule strings in source order across blocks. The written concept retains their nesting. The checker skips rules under unrecognized lines. |

`Set.owner` identifies who supplies member identities (`Owner::Concept`
or `Owner::Parameter`). `Set.declared` distinguishes `Declared::Written`
from `Declared::Implicit`. A parameter can own either kind of set.

The checker uses the explicit singular for `Set.member` or removes a
final `s` from the set name. If neither applies, `Set.member` is `None`.

### Classifications and stages

Each distinct classification value defines a stage of its set.
In Publishing, the field `status` has type `Status`. Its values `Draft`
and `Published` define the stages `Draft Notes` and `Published Notes`.
`SubsetKind::Stage` records the classification name (`Status`) and the
defining field (`status`).

`Schema.subsets` lists declared subsets first, in source order. An
explicit stage declaration supplies the stage's fields and keys at
that position. Stages without declarations follow in classification
and value order.

### Fields and keys

`schema::Field` has a resolved name and a `Type`. If the author omits
the name, the checker joins the type words and lowercases the first
letter. `Type::Member` identifies the set by name. `Type::SubsetMember`
adds the qualifier. `Type::Value` and `Type::Classification` name the
respective types.

`Type::Collection` contains the element type. For a set field, nested
fields describe each owner–element pair. Keys apply within one owner.
A seq field has no nested fields or keys. Collection fields cannot
be optional or unique.

`Unique.fields` lists field names. Keys from field modifiers precede
keys from `unique` lines. `Subset.fields` omits inherited fields.
A subset's keys can refer to fields on its base set.

## Signatures

`written::Signature` represents both actions and queries. Its `outputs`
is `None` when the author omits the output clause. An explicit `: ()`
gives `Some(Outputs)` with no parts and an error. Refusals and prose
have separate vectors. A refusal without a condition has `when: None`.

`schema::Action` and `schema::Query` each have vectors of input and
output parts. Each `schema::Part` has a resolved name. Its `ty` describes
one value. Its `count` specifies how many (`written::Count`). A set or
seq part requires a written name. For unnamed parts, the checker derives
the name as it does for fields.

An action without outputs has an empty output vector. The checker keeps
valid refusal codes and their optional condition text on the action.
It does no semantic checking of behavior prose or conditions.

A query requires at least one output and cannot refuse. The checker
omits queries with no usable outputs. An absent `queries` section gives
an empty `Schema.queries` vector.

`Query.shape` counts rows. Each output part's `count` applies within a
row. In the [signatures](../../../notes/spec/02-actions-and-queries.md)
below, `latest` can return no row. `pinned` requires a row and allows
the note to be absent.

| Signature | `written::QueryShape` | Output `written::Count` |
| --- | --- | --- |
| `latest(Author) : optional (Note)` | `Optional` (zero or one row) | `One` |
| `pinned(Author) : (optional Note)` | `One` (one row) | `Optional` |
| `published(Author) : many (Note)` | `Many` (zero or more rows) | `One` |

## `Diagnostic` and `Kind`

`concept::Diagnostic` is an alias for
[`source::Diagnostic<Kind>`](../../source/src/diagnostic.rs).
Match on the stable [`Kind`](../src/report/diagnostic.rs) to identify
the problem. Match on `Severity` for `Error` or `Warning`. Message wording
can change. `Display` prints `line:column: severity: message` followed by
the optional hint on a new line indented two spaces.

`Diagnostic.at` and positions in `written` use `concept::Position`.
Lines and columns start at 1. Columns count Unicode scalar values in the
original line, including indentation. The reader skips an initial byte
order mark. Normalization can change a name's length. Use the input
to determine the source span.

The reader sorts diagnostics by position. A line can have several
warnings or one ordinary error. `Kind::MissingSection` can share the
header position with other diagnostics. See
[diagnostic selection](how-it-reads.md#which-diagnostics-appear-and-in-what-order)
for the precedence rules.
