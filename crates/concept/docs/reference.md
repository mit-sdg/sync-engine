# `concept` API reference

## `read` and `Reading`

`pub fn read(source: &str) -> Reading` takes the complete text of one
concept. The [result](../src/lib.rs) owns its data. You can drop the
input unless you need the original spelling, whitespace or comments.

The two optional fields always appear together.

| Header | `concept: Option<written::Concept>` | `schema: Option<schema::Schema>` |
| --- | --- | --- |
| Readable, including after repair | `Some` | `Some` |
| Missing or unreadable | `None` | `None` |

`Reading.diagnostics` is a `Vec<Diagnostic>` in either case. A repaired
header produces an error. Even without a header, the reader checks the
sections and returns their diagnostics.

For code generation, require a schema and no `Severity::Error` diagnostics.
Warnings alone allow use of the schema. After an error, an editor can
still inspect the recovered data. References can be incomplete. For
example, a [unique key](../tests/check_uniques.rs) can name a field
missing from the schema because its type failed to resolve.

## `written::Concept`

The [written types](../src/written.rs) preserve the reader's interpretation
of the source before name resolution. They include accepted repairs.
For example, [`wiht`](../README.md#how-a-file-is-read) still sets
`Declaration.with`. Use the input text to recover the spelling.

`Name` pairs an NFC-normalized string with its source position. `Text`
pairs prose or unrecognized text with a position. Purpose and principle
point to their headings. If either section is missing, its text is empty
and its position is column 1 of the header line. A rule points to
`Rule:` and stores just the text after it.

| Source | Written representation |
| --- | --- |
| State | `Vec<TopLevel>` holds declarations, rules and unrecognized lines in source order. Each declaration owns its `Member` entries. |
| Block | A member is a field, a `UniqueLine`, a rule or an unrecognized line. A field can have members of its own. |
| Unreadable state line | `Unrecognized` at either level retains the line text and any children assigned to it. |
| Actions | A vector of `Signature` entries. A missing section and an empty section both give an empty vector. |
| Queries | `None` for an absent section. `Some` holds the signatures of a present section, even if the vector is empty. |

A declaration stores its `Count` and type words separately. Its
`singular` records only an explicit member type. If the reader recovers a
missing `with`, `members` can be nonempty while `with` is false.

A field keeps its optional written name separately from its `FieldKind`.
The kind distinguishes a value, a collection and a classification. A
`Value` still holds type words at this point. In the
[Publishing example](../README.md#reading-a-concept), `an Author` and
`a Title` both have this form.

## `schema::Schema`

The [schema types](../src/schema.rs) use resolved names without positions.
In Publishing, `author` refers to a member of `Authors`. The checker
supplies that set for the parameter `Author`. The `title` field holds an
opaque value of type `Title`.

### State and ownership

| Schema entry | Meaning |
| --- | --- |
| `sets` | Top-level sets and seqs, distinguished by `written::Collection`. Written sets and seqs come first, then implicit sets in parameter order. |
| `singletons` | One-word singleton declarations. `SingletonCount::Exactly` requires one instance and `AtMost` allows absence. |
| `subsets` | Each entry names its base set and qualifier. `SubsetKind` distinguishes a plain set or seq, a singleton slot and a classification stage. |
| `classifications` | One `ClassificationType` per bound type name. Its distinct values follow the first definition's order. |
| `value_types` | Distinct opaque type names in first-use order during checking. The checker visits set and seq blocks first, then singletons, then subsets. Signatures follow in source order. |
| `rules` | Rule strings in source order across blocks. The written tree retains their nesting. |

`Set.owner` distinguishes identities supplied by the concept from those
supplied by a parameter. `Set.declared` records whether the set has a
declaration in state. A parameter can own either a written set or an implicit one.
`Set.member` is `None` if the set name lacks a final `s` and the
declaration supplies no singular.

### Classifications and stages

A single `FieldKind::Classification` in the `Notes` block contributes to
three parts of the Publishing schema.

![The status field on Notes has type Status. The classification lists Draft and Published. The subsets are Draft Notes and Published Notes.](images/classification.svg)

`SubsetKind::Stage` records the classification type and defining field
name. Declared subsets come first in source order. A declaration for a
stage supplies its fields and keys at that position. Stages without
declarations follow in classification and value order.

### Fields and keys

`schema::Field` has a resolved name and a `Type`. If the author omits
the name, the checker joins the type words and lowercases the first
letter. `Type::Member` identifies the set by name. `Type::SubsetMember`
adds the qualifier. `Type::Value` and `Type::Classification` name the
respective types.

For a collection field, `Type::Collection` contains the element type.
On a set field its nested fields describe the owner–element pair and its
keys apply within one owner. A seq field has no nested fields or keys.
Collection fields cannot be optional or unique.

A `Unique` contains field names. Keys from field modifiers precede keys
from `unique` lines. A subset's own fields omit inherited fields, but its
keys can refer to fields on the base set.

## Signatures

`written::Signature` represents both actions and queries. Its `outputs`
is `None` when the output clause is absent. An explicit `: ()` gives
`Some(Outputs)` with no parts and an error. Refusals and prose have
separate vectors. A refusal without a condition has `when: None`.

In the schema, `Action` and `Query` each have vectors of input and output
parts. Each `schema::Part` has a resolved name. Its `ty` describes one
value and its `written::Count` describes how many. A set or seq part
needs a written name. A part with no written name follows the same
naming rule as a field.

An action without outputs has an empty output vector. The checker keeps
valid refusal codes and their optional condition text on the action.
It does no semantic checking of behavior prose or conditions. A query
has no refusals and needs at least one retained output. An absent
`queries` section gives an empty `Schema.queries` vector.

`Query.shape` counts rows. Each output part's `count` applies within a
row. In these [query signatures](../../../notes/spec/02-actions-and-queries.md),
`latest` can return no row. `pinned` requires a row but allows the
note to be absent.

| Signature | `written::QueryShape` | Output `written::Count` |
| --- | --- | --- |
| `latest(Author) : optional (Note)` | `Optional` (zero or one row) | `One` |
| `pinned(Author) : (optional Note)` | `One` (one row) | `Optional` |
| `published(Author) : many (Note)` | `Many` (zero or more rows) | `One` |

## `Diagnostic` and `Kind`

`concept::Diagnostic` is an alias for
[`source::Diagnostic<Kind>`](../../source/src/diagnostic.rs).
Match on the stable [`Kind`](../src/report/diagnostic.rs) for a particular
problem and on `Severity` for `Error` or `Warning`. Message wording can
change. `Display` prints `line:column: severity: message` followed by the
optional hint on a new line indented two spaces.

`Diagnostic.at` and positions in `written` use `concept::Position`.
Lines and columns start at 1. Columns count Unicode scalar values in the
original line, including indentation. An initial byte order mark does
not count. Normalization can change the length of a name, so its stored
length need not match the source span.

Diagnostics are sorted by position. A line can have several warnings or
one ordinary error. `Kind::MissingSection` can share the header position
with other diagnostics. See [diagnostic selection](how-it-reads.md#diagnostics)
for how the reader chooses between competing errors.
