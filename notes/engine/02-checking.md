# Checking a concept

The checker turns the written concept into a schema with resolved names
and types. This includes the state, actions, and queries. The store checks
promises about actual members and field values when a flow commits.
[The store and transactions](05-store.md) describes those checks.

## Entry point and schema

`concept::read` returns a `Reading` with `concept: Option<written::Concept>`,
`schema: Option<schema::Schema>`, and `diagnostics: Vec<Diagnostic>`. The
written concept retains names and locations. The schema describes the
checked meaning. Both are present when the header can be read, even when
the rest of the file has errors. Use the schema for code generation only
when there are no errors.

The schema holds parameters, sets, singletons, subsets, classification types,
action and query signatures, value type names, and the text of `Rule:` lines.
A set records its collection kind, owner, declaration status, optional
singular member name, fields, and unique keys. A subset records its base set
and qualifier. Its kind records either a set or seq, an exact or optional
singleton slot, or a stage with its classification type and defining field.

## Names

- A top-level set or seq has one name. Its member type is the explicit
  singular, as in `Categories (Category)`, or the name minus its final
  `s`. A missing singular leaves the member type unknown and the set's block
  available for checking. If this is the file's only missing singular and
  later unresolved member references all use the same word, the diagnostic
  can suggest that word as the singular.
- A set whose member type is a parameter belongs to that parameter. Without
  such a declaration, `[User]` gets an implicit set named `Users`. A
  declaration named `Users` cannot assign it a different member type.
- A one-word declaration with `a` or `an optional` is a singleton.
  Singletons reject explicit singulars and names that collide with a set or
  member type. Duplicate parameters, declaration names, and set member
  types are errors. The checker checks a rejected declaration's block
  locally, without adding its fields to the schema.
- A subset declaration has exactly two words. The first is its qualifier.
  A set or seq subset uses the base set's plural name, as in
  `a set of Published Items`. A singleton subset uses its member type, as
  in `an optional Featured Item`. The base must exist. Qualifiers are
  unique within each base set. A subset uses the base set's singular.
- A value type name cannot take a set's name, a subset qualifier, or a
  classification value. This applies in fields and signatures. If the name
  identifies one set with a known member type, the checker suggests that
  member type and retains it in the recovered schema.

## Classifications and stages

A classification such as `a Status that is Draft or Published` defines a
field named `status` of type `Status`. Classification declarations belong
directly in top-level set or seq blocks. A field elsewhere can use
`Status` as its type.

Each distinct classification value defines a stage of the set. If the state
declares that stage explicitly, as in `a set of Published Items with`, that
block supplies the stage's fields and uniqueness rules. Stage declarations
use `a set of`, even for a stage of a seq. The schema lists declared subsets
in source order, then stages without declarations in classification order.

A classification type name cannot also name a member type or singleton.
Declarations of the same classification type must have the same set of
values. A list cannot repeat a value. Within a set, two classification
fields cannot share a value because that value would name the same stage.
The first stage binding is retained and values that do not clash still
define stages.

## Fields and uniqueness

A field uses its written name or derives one in camel case from its type
words. `a Verified User` gives `verifiedUser` and `a set of Tags` gives
`tags`. Field names are unique within the block. A subset's scope also
includes the fields of its base set.

A single type word resolves to a member type, a classification type, or an
opaque value type supplied by the implementation. A singleton cannot be a
field type. Two words in a state field identify a subset member, with the
qualifier first and the base member type second.

A named collection field uses its element type as written, as in
`an items seq of Item`. An unnamed field uses plural words. The last word
supplies the singular from the set it names, an explicit singular, or the
word with its final `s` removed, in that order. An explicit singular on a
field naming a known set must agree with that set. A named collection field
takes no explicit singular. Collection fields cannot be optional or unique.
A set field's `with` block gives fields and uniqueness rules per
owner–element pair. Seq fields can repeat elements and have no pair fields.

A `unique` modifier makes a one-field key. A `unique` line can name fields
throughout its scope, including fields written later. Members missing an
optional key field do not collide. A `unique` line that names an optional
field gets a warning. Collections cannot be key fields. A singleton's own
block has no uniqueness rules. Repeating a field in one key or declaring the
same key twice is an error. Key equality for this check ignores field order.
The schema records modifiers in field order before keys declared on
`unique` lines.

## Action and query signatures

Actions and queries share a namespace. A signature name starts with a
lowercase letter. The checker resolves the input and output parts and checks
names for duplicates within each list. A part names one type. A collection
part needs a written name, and a signature takes base member types when
referring to members.

An action can omit outputs. If it writes an output list, the list has at
least one part and has no `optional` or `many` shape prefix. An action's
refusal codes start with uppercase letters and are unique within the action.
A query needs at least one output part and has one, optional, or many
results. Refusal lines in a query are errors.
[Actions and queries](../spec/02-actions-and-queries.md) gives the forms.

## Near misses

The checker warns about these names and forms where they can be read.

- A subset qualifier that matches another set's member type or a parameter.
- A written field name one edit from `optional` or `unique`.
- An opaque value type one edit from a member or classification type when
  both names have at least five characters. Short names coincide too often.
- A pair field that matches a field on the element or its base set. Both
  fields are kept because they belong to different data.
- A classification with one value. Every member belongs to that stage.
- A set name ending in `ss` without an explicit singular, as in
  `a set of Address`.
- Likely irregular plurals without an explicit singular. The checker
  recognizes a value type or parameter with a final `y` changed to `ies`,
  or with `es` appended, as in `Categories (Category)` or
  `Classes (Class)`.

## Order of work

The checker binds parameters, sets, singletons, and declared subsets,
then indexes field names and binds classifications and stages. This lets
fields and subsets use names declared later in the file. It checks fields
and uniqueness block by block, collects rule text, and checks action and
query signatures in source order. It registers opaque value types at their
first retained use in this traversal.

The report layer sorts diagnostics by source position. It keeps one error
per line, with a separate exception for missing sections, and suppresses
warnings on lines with an error. Independent mistakes can still be
reported when part of a declaration cannot be resolved.
