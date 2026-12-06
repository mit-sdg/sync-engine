# Checking a concept: design

The checker turns "what was written" (`written.rs`) into a **schema**: what the
concept's state means, with every name resolved. It reports every rule from
`notes/ssf/` that can be checked by reading one concept. Nothing here runs the
engine; promises checked at commit belong to the store, later.

## Entry point and public surface

The crate's public surface is `read`, `Reading`, the diagnostic types
(`Diagnostic`, `Kind`, `Position`, `Severity`), and two public modules:
`spec::written` (what was written) and `spec::schema` (what it means). Types
are not re-exported at the crate root, so names such as `Field` exist once in
each module and never need aliases.

`spec::read` keeps its signature and gains one field:

```rust
pub struct Reading {
    pub concept: Option<Concept>,   // what was written
    pub schema: Option<Schema>,     // what it means; None when there is no concept
    pub diagnostics: Vec<Diagnostic>,
}
```

A schema is produced even when there are errors, from whatever could be
resolved, so later stages and the editor have something to work with. It is
only trustworthy when there are no errors.

**Recovery: report once, keep what was written.** After a mistake is reported,
the checker keeps as much of the line as it can, so later references resolve
and give no second message. A repeated declaration takes the first one's
place; a classification that breaks a rule still gives its field a type and
still adds the stages that don't clash. Only a set declaration that cannot be
kept (a reserved parameter name, a second set with the same member type, a
missing singular) is dropped; the words it wrote go on one list, together
with every word of a line that matched no form (at any depth). A word on that
list never gets an "unknown name" error, in any position (member type,
qualifier, containment subject or target, subset base), and a field name in a
`unique` line is skipped when it is such a word with its first letter
lowercased. Member types and set names owned by a kept set are left off the
list, so with `a set of Items` kept, `a Trusted Item` is still an error. The
blocks of dropped declarations are not checked (like the fields of a repeated
declaration), so a mistake inside one shows up once the declaration is fixed.
A classification on a field whose name
is already taken (in its block, or for a subset, in its set) is still
collected, so its type and its stages that don't clash exist, but quietly:
the duplicate field is its only message. Classifications are collected in
block order (sets first, as fields are checked), so a type's value order
comes from the first line in that order.

## The schema (`schema.rs`)

```rust
/// What a concept's state means, with every name resolved.
pub struct Schema {
    pub concept: String,
    pub parameters: Vec<String>,
    pub sets: Vec<Set>,
    pub singletons: Vec<Singleton>,
    pub subsets: Vec<Subset>,       // declared subsets in source order, then undeclared stages
    pub classifications: Vec<ClassificationType>,
    pub containments: Vec<ContainmentRule>,
    /// Value types, in schema order (sets, singletons, subsets). The implementation must define each.
    pub value_types: Vec<String>,
    /// The text of `Rule:` lines.
    pub rules: Vec<String>,
}

/// A top-level set or seq, or the implicit set of a parameter.
pub struct Set {
    pub name: String,          // "Items"
    pub member: String,        // "Item"
    pub collection: Collection, // Set or Seq (reused from written.rs)
    pub owner: Owner,
    pub declared: Declared,
    pub fields: Vec<Field>,
    pub uniques: Vec<Unique>,
}

pub enum Owner {
    /// The concept creates the members' identities.
    Concept,
    /// The members come from outside, through a parameter.
    Parameter,
}

pub enum Declared {
    Written,
    /// A parameter's set that the state never declares.
    Implicit,
}

/// `a Limits with …` or `an optional Terms with …`.
pub struct Singleton {
    pub name: String,
    pub count: SingletonCount,
    pub fields: Vec<Field>,
}

pub enum SingletonCount { Exactly, AtMost }

/// A subset of a top-level set.
pub struct Subset {
    pub qualifier: String,     // "Published"
    pub set: String,           // the top-level set, "Items"
    pub kind: SubsetKind,
    /// Fields only members of this subset have (stage fields included).
    pub fields: Vec<Field>,
    /// Uniqueness scoped to this subset.
    pub uniques: Vec<Unique>,
}

pub enum SubsetKind {
    /// `a set of Flagged Notes`, `a seq of Pinned Reviews`
    Plain { collection: Collection },
    /// `a Root Folder`, `an optional Featured Item`
    Singleton { count: SingletonCount },
    /// A value of a classification: `Published Items` from
    /// `a Status is Draft, Published, or Archived`.
    /// `within` names the subset whose block declared the classification
    /// (`Released` for `Late Grades`), or `None` when it is declared on the set.
    Stage { classification: String, within: Option<String> },
}

pub struct Field {
    pub name: String,
    pub ty: Type,
    pub optional: bool,
}

pub enum Type {
    /// An opaque value type, defined by the implementation.
    Value(String),
    /// A member of a set: `an Author` (a parameter's set), `a Category`.
    Member { set: String },
    /// A member of a subset: `a Verified User`, `a Resolved Note`.
    SubsetMember { set: String, qualifier: String },
    /// `a Status is …`; the values are in `Schema::classifications`.
    Classification(String),
    /// `a set of Tags`, `an items seq of Item`, `a set of Parts with …`.
    Collection {
        collection: Collection,
        element: Box<Type>,
        /// Fields of each (owner, element) pair, from a `with` block.
        fields: Vec<Field>,
        /// Uniqueness within one owner.
        uniques: Vec<Unique>,
    },
}

/// No two members in scope share these fields' values.
pub struct Unique { pub fields: Vec<String> }

pub struct ClassificationType {
    pub name: String,          // "Status"
    pub values: Vec<String>,   // ["Draft", "Published", "Archived"]
}

/// `a Trusted User is Verified`: every member of the subject subset is in the target.
pub struct ContainmentRule {
    pub set: String,           // "Users"
    pub subject: Option<String>, // Some("Trusted"); None for the whole set
    pub target: String,        // "Verified"
}
```

## The checker (`core/check/`)

```text
core/check/mod.rs              runs the passes in order; returns the schema and raw problems
core/check/names.rs            sets, singletons, parameters, plurals, subset declarations
core/check/classifications.rs  classification types
core/check/stages.rs           stages and what they lie inside
core/check/fields.rs           one pass per block: fields, uniqueness, field warnings
core/check/types.rs            resolving type words and collection elements
core/check/resolve.rs          looking names up in their scopes
core/check/containment.rs      containment sentences
core/check/warnings.rs         the near-miss warnings, called from the passes above
```

The steps below are the rules, grouped by topic. The code runs fewer passes
than there are steps (see "Order of work"). Message wording goes in
`report/messages`, with a new `Kind` per message.

### Step 1: names

- **Parameters.** Each parameter `P` has a set named `P` + `s`. If the state
  declares that set (`a set of Users with` beside `[User]`), it is that set,
  with `Owner::Parameter`; otherwise an implicit, empty one is added
  (`Declared::Implicit`).
- **Top-level sets.** A one-word declaration with `a set of` or `a seq of` is a
  set. Its member type is the explicit singular if written
  (`Categories (Category)`), otherwise the name minus a final `s`.
  - Error: the name does not end in `s` and has no explicit singular
    (`a set of People`); suggest `a set of People (Person)`.
  - If the member type is a parameter, the set belongs to that parameter.
- **Singletons.** A one-word declaration with `a` or `an optional`.
  - Error: an explicit singular on a singleton.
- **Duplicates and collisions.** Error: two declarations with the same name;
  two sets with the same member type; a singleton named like a set, a member
  type, or a parameter. A repeated declaration's block is read as part of the
  first declaration for classifications (so its stages exist), but its fields
  are not checked.

### Step 2: subsets and stages

- A two-word declaration `Q P` declares a subset with qualifier `Q`.
  - With `a set of` or `a seq of`, `P` is a set's **plural** name:
    `a set of Published Items`.
  - With `a` or `an optional`, `P` is a set's **member** type:
    `an optional Featured Item`.
  - Error: no such set.
- Error: three or more words (`Trusted Verified Users`). Suggest one qualifier
  and a containment sentence.
- Error: an explicit singular on a subset (`a set of Published Items (Item)`);
  a subset's members are its set's members.
- **Stages.** Every value of every classification on a set (found in step 3's
  collection of classification lines; see "Order of work" below) creates a
  `SubsetKind::Stage` subset, even if never declared. A declaration whose
  qualifier is such a value adds its fields and uniques to that stage, and must
  use `a set of`; otherwise error ("a classification value cannot be a
  singleton subset"). A classification declared on a subset (a stage
  classification, such as `a Timeliness is Late or Punctual` under
  `a set of Released Grades with`) makes stages of the **top-level** set:
  `Late Grades`, recorded as lying inside `Released`
  (`Stage { classification: "Timeliness", within: Some("Released") }`). A
  stage's block inherits the fields of its set and of every subset it lies
  inside, following the chain (`Late` inside `Released`, `Released` inside
  nothing): a field name repeated from any of them is a duplicate, and
  `unique` lines may name any of them. Blocks are checked after the blocks
  they inherit from.
- Error: the same subset declared twice.
- **Order.** `schema.subsets` lists declared subsets in source order, then
  stages that are never declared, in the order of their classification lines.
  A declared subset that turns out to be a stage keeps its place and becomes a
  `Stage` subset.

### Step 3: classifications and fields

Fields are read for every block: sets, singletons, subsets, and the `with`
blocks of set fields.

- **Field names.** The written name, or else the type words joined in camel
  case: `a Verified User` → `verifiedUser`. For a collection with no written
  name, the field is named for its plural words: `a set of Tags` → `tags`.
  Error: two fields with the same name in one block. For a subset, the block
  includes the fields of its set.
- **Value field types**, from the type words:
  - one word: a parameter → `Member` of its set; a set's member type →
    `Member`; a classification type → `Classification`; a singleton's name →
    error (a field cannot hold a singleton); anything else → `Value`, recorded
    in `value_types`;
  - two words `Q M`: a subset of the set whose member is `M`, with qualifier
    `Q` → `SubsetMember`; otherwise error;
  - three or more words: error.
- **Collection fields.** With a written name (`an items seq of Item`), the
  words are the element type as written. Without one (`a set of Tags`), the
  words are plural, and only the **last** word is replaced to get the element
  type: by the explicit singular if written (`a set of Verified People (Person)`
  → `Verified Person`); else, if the last word is a declared set's plural name,
  by that set's member type (`a set of Categories` → `Category`); else by the
  word minus a final `s` (error if there is no `s`). The element type is then
  resolved as above. A `with` block's fields and uniques belong to each
  (owner, element) pair.
  - Error: an explicit singular that is not the member type of the declared
    set its last word names (`a set of People (Human)` beside
    `a set of People (Person)`).
  - Error: `optional` on a collection (an empty collection already means
    absence).
  - Error: a `with` block on a `seq` field. Fields on a seq field are not
    designed yet, because a field seq may repeat and actions cannot yet point
    at a position. Only set fields take a `with` block.
  - Error: an explicit singular on a collection field with a written name
    (`an items seq of Item (Item)`); the written words are already the
    element type.
  - Error: `unique` on a collection (uniqueness over a whole collection is
    dropped). The hint names the two alternatives: a field on the element's
    side (`a set of Learners with an optional Team`) or a membership set with
    `a unique Learner`.
- **Classifications.** `a Status is …` is a field of type
  `Classification("Status")`, named `status` unless written.
  - The same type name used in two places must have the same values; otherwise
    error ("give the second one another name").
  - Two classifications on one set (including its stages' classifications)
    must not share a value, since both would name the same subset. One
    message per line, at the first shared value; the other values still
    become stages.
  - A classification type must not share a name with a set's member type, a
    parameter, or a singleton (`a Priority is Low or High` beside
    `a set of Priorities (Priority)`): one type name means one type.
  - A classification on a subset must not have that subset's own qualifier
    as a value (`a set of Published Items with` / `a Visibility is Published
    or Hidden`): membership would be decided by a field only its members
    have.
- **`unique` modifier.** Adds a one-field `Unique` to the block. Error on a
  singleton's own field.

### Step 4: uniqueness and containment

- **`unique` lines.** Every name must be a field in the block's scope: the
  block's own fields, plus the set's fields for a subset. Error otherwise.
  Error when a name is a collection field, since uniqueness over a whole
  collection is dropped.
  Error inside a singleton's own block. A warning when a named field is
  optional: members without it never collide.
- Error: a field named twice in one line (`unique item and item`); the same
  fields made unique twice in one block, in any order, by modifier or line
  (`a unique Email` and `unique email`). Each is recorded once. A block's
  uniques are its `unique` modifiers in field order, then its `unique` lines
  in order, so when a line repeats a modifier, the line gets the error.
- **Containment.** `a Q M is T`:
  - `Q M` must be a subset of the set whose member is `M`; error otherwise;
  - `T` must be the qualifier of a subset of the same set; error otherwise;
  - a warning when the subject is a top-level set (`a Grade is Released`): it
    forces every member into `T`. It is still recorded, with no subject
    (`ContainmentRule.subject` is `None`);
  - when the subject's last word is a set's plural name
    (`a Trusted Users is Verified`), the error suggests the member type;
  - the subject qualifier and the target are checked independently, so two
    bad names give two messages;
  - a warning when two sentences make two subsets equal;
  - error: the same sentence written twice (recorded once);
  - error: a subject that is its own target (`a Trusted User is Trusted`),
    which says nothing (not recorded).

### Step 5: near misses (warnings)

- **Accidental subsets.** A subset qualifier that is another set's member type
  or a parameter (`a set of Recipe Ingredients` beside `Recipes`).
- **Keyword-like field names.** A field name one letter from `optional` or
  `unique` (`an optinal Note`), the modifiers that come before a field name.
  Typos of `set`, `seq`, or `with` break the line instead, and the grammar's
  hint already covers them; checking them here would flag ordinary names such
  as `seat`.
- **Value types close to known names.** A value type one letter from a set's
  member type, a parameter, or a classification type, when both names are at
  least five letters long. Shorter names differ by one letter all the time
  (`Code` and `Mode`, `Note` and `Node`), so warning on them would mostly be
  wrong.
- **Pair fields that shadow element fields.** A field inside a set field's
  `with` block with the same name as a field of the element's own set (or,
  for a subset element, of that subset or any subset it lies inside)
  (`an Amount` on Ingredients and inside Recipes' `a set of Ingredients
  with`): one indentation level is the whole difference in meaning. Both
  fields are kept.
- **A value type named like a set.** A value type equal to a declared set's
  plural name (`a pinned set of Notes`, where a named collection takes its
  words as the element type): suggest the member type (`Note`).
- **A missing singular on an irregular plural (decided 2026-12-06).**
  `a set of People` keeps the set, with an unknown member type: one error at
  the declaration (`MissingSetSingular`), and the block is still checked. A
  lookup that needs a member type and finds none fails because of that
  declaration and gives no message (a `Q M` subset member, a singleton subset
  such as `an optional Featured Person`, a containment subject). Value-type
  positions are unaffected. While the singular is missing, an unrelated typo
  in a member-type position is also silent. The hint names the author's own
  word when the file uses exactly one undeclared member-type word: "`Person`
  is used below as a member type: write `a set of People (Person)`." No
  inflection: the word comes from the file.
- **Trivial or contradictory state (decided 2026-12-06: warnings, not
  errors; SSF does not forbid a trivial model).** A classification with one
  value (`a Status is Draft`): every member is in that one stage. A
  containment between two stages of one classification (`an Open Note is
  Closed`): a member is never in both, so the subject is always empty.
- **A set name that looks singular (decided 2026-12-06).** A set name ending
  in `ss` with no explicit singular (`a set of Address` gives the member type
  `Addres`): suggest `a set of Addresses (Address)`. An exact ending, like the
  irregular-plural rule below; no general inflection.
- **Irregular plurals of a parameter.** With `[Category]`, a declaration
  `a set of Categories` (no singular) or a field `a set of Categories` would
  silently mean a second set or the value type `Categorie`: warn and suggest
  `(Category)`.
- **Irregular plurals.** When a set has no explicit singular and its name is
  the value type with a final `y` replaced by `ies` (`a Category` beside
  `a set of Categories`) or the value type plus `es` (`a Class` beside
  `a set of Classes`), suggest the explicit singular:
  `a set of Categories (Category)`. These are the endings where dropping a
  final `s` gives the wrong member type. A looser test (the set's name starts
  with the value type minus its last letter) flagged `a Voter` beside
  `a set of Votes`.

### Order of work

Four passes, so that names can be used before they are declared:

1. **Names:** parameters, sets, singletons, and subset declarations. Each
   block gets its target (`Set`, `Singleton`, or `Subset`, by index).
2. **Classifications:** types and stages, over every block.
3. **Fields:** one pass per block, set and singleton blocks first, then subset
   blocks (a subset inherits its set's fields). Each field's name, type,
   modifiers, `with` block, and warnings are handled where the field is read;
   `unique` lines are resolved at the end of their block, so they may name a
   field written below them.
4. **Containment** sentences.

Then `Rule:` text is collected and `value_types` is computed from the finished
schema. The accidental-subset warning is given in the names pass, where the
subset's set is found.

## Tests

One test file per step (`tests/check_names.rs`, `tests/check_subsets.rs`,
`tests/check_fields.rs`, `tests/check_rules.rs`, `tests/check_warnings.rs`),
using real `.concept` text through `spec::read`, and matching on `Kind`. Each
rule above gets at least one passing and one failing case. The eleven example
concepts must check with no diagnostics, and new bad files go in
`concepts/bad/` with expected messages.

## Code layout notes

- The checker emits raw problems (`problem.rs`); `report/` turns them into
  diagnostics, and `report/messages` holds all wording.
- Each subset declaration's parent is resolved once, and the result is reused
  by every step that needs it.

## Small decisions made here

- A set name must end in `s` or have an explicit singular.
- An explicit singular on a singleton is an error.
- A field cannot hold a singleton; to point at one, there is nothing to point
  at, since the singleton is the concept's own state.
- A field may name a classification type defined elsewhere in the concept
  (`a Status`), and gets the same type.
