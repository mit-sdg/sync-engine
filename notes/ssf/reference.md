# SSF reference

Details for people writing concepts, beyond the proposal.
[introduction.md](introduction.md) is the source of truth for what SSF means;
this file lists the finer rules the checker enforces and what the engine does
with them. Names in parentheses are the checker's diagnostic kinds.

## Names

- **Plurals.** A set is named by its member type plus `s`. For any other
  plural, write the singular: `a set of Categories (Category)`, `People
  (Person)`, `Classes (Class)`. There is no dictionary, so the rule works in
  any language. A name with no final `s` and no written singular is an error
  (`MissingSetSingular`).
- **Letter case carries meaning.** Types start uppercase and fields
  lowercase. `unique Email` declares a new unique field; `unique email`
  constrains an existing one. `a Verified User` is a field `verifiedUser`
  holding a verified user; `a verified User` is a field `verified` holding any
  user.
- **Two fields of the same type need their own names** (`a sponsor User`, `a
  candidate User`; otherwise `DuplicateField`).
- **Collection fields.** An unnamed collection field is named for its plural
  (`a set of Tags` gives a field `tags` of `Tag`); its element type comes from
  a declared set's singular. A collection field with a written name can't
  also give a singular (`NamedCollectionSingular`, `CollectionSingularMismatch`).
- **One name per type:** a set's singular, with no aliases.

## Value types

- **What a value type is.** Any capitalized name in the state that isn't a
  set, subset, parameter, classification, or singleton. Nothing declares it;
  it exists because it's used. It can be any Rust type, including a small
  struct.
- **It can't reuse a name the concept already uses:** a set name, a
  classification value, or a subset qualifier, in the state or in a signature
  (`ValueTypeNameInUse`; `submit(Draft)` should take the member and refuse).
  Near misses get a warning (`NearValueType`, `ImplicitSetSingular`).
- **One name is one type within a concept;** `a StartsAt` and `an EndsAt` are
  two unrelated types. Write `a startsAt Time` and `an endsAt Time` to compare
  them.
- **No built-in names.** `Boolean`, `Count`, `Text`, and `Time` are ordinary
  value types too: each concept's implementation defines them. What a
  composition needs from a value (a condition, a literal, the current time) it
  gets through traits the implementation provides; see
  `../compositions/02-language.md`, "Value types".
- **Equality.** `Eq` and `Hash` must agree. Changing a type's equality changes
  what is stored as unique, so it bumps `Wire::NORMALIZATION_VERSION`, which a
  start checks; values are re-normalized on load, and new collisions stop the
  start. When normalization is part of a value's meaning, give it its own type
  (`PolicyName`, not a general `Name`).

## Classifications

- **Only directly in a top-level set or seq**
  (`ClassificationOutsideTopLevelCollection`; in a subset, move it to the
  set; on a singleton or set field, use a value type).
- **Names:** one type name has one list of values, though it may be shared
  across sets (`ClassificationValuesDiffer`); two classifications on one set
  can't share a value (`SharedStageValue`); a type name can't collide with a
  member type, parameter, or singleton (`ClassificationTypeCollision`); a value
  can't repeat.
- **Values** are one capitalized word each (`InReview`, not `In Review`, which
  would read as a subset). A long list can wrap onto the next indented line
  after `that is`.
- **`a set of Done Tasks with`** adds fields to an existing stage; it doesn't
  declare a new subset. A stage can't be declared as a singleton subset
  (`StageDeclaration`).
- **A one-value classification** gets a warning (`SingleClassificationValue`).
- **Optional:** `an optional Outcome that is Upheld or Dismissed` puts a member
  in at most one stage, and in none until it has an outcome. Use it when
  "nothing yet" really is nothing; name a waiting stage instead when it has
  fields of its own or something refers to it.
- **Optional and unique together:** `an optional unique Medal that is Gold,
  Silver, or Bronze` allows one gold, one silver, one bronze, and no medal for
  everyone else.
- **On the wire,** a value is its declared word (`"Upheld"`), and a stage with
  fields is `{ "kind": "Done", "fields": { ... } }`. Clients get string unions.

## Subsets

- **A name is one qualifier plus its set.** With `a set of`, the set is named
  in the plural (`a set of Open Flags`); with `a` or `an optional`, by its
  member type (`an optional Pinned Note`). Stacked qualifiers are an error
  (`SubsetWordCount`), as is an unknown set (`UnknownSubsetSet`).
- **Accidental subsets.** `a set of Recipe Ingredients` beside `Recipes` gets a
  warning (`AccidentalSubset`): you probably meant fields on a set field, or a
  one-word type.
- **A parameter's set always exists,** declared or not, so `a set of Banned
  Users` works beside `[User]`; the name is reserved (`ParameterSetName`).
- **Not types in signatures** (`SubsetPartType`): take the member and refuse.
- **A subset can be a seq,** with its own order.

## Uniqueness

- **Two forms:** the modifier `a unique Email` and the line `unique item and
  voter` (or `unique person, target, and kind`; the last comma is optional,
  and field order doesn't matter). Modifiers go in a fixed order: `an optional
  unique Email`. Errors: `unique` on a singleton's own field, a repeated field,
  a key made unique twice.
- **Absent values don't collide:** a member is constrained only when it has
  every value the key names (`OptionalUniqueField` warns).
- **In a set field's block,** `unique` means within one owner (two recipes may
  share a step; one recipe can't have it twice).
- **Swaps:** only the committed state is checked, so swapping two values in
  one request commits. A lookup made mid-swap that finds two rows is a fault,
  so look up before swapping.
- **Lookups are scoped:** `find_open_by_reporter_and_target` is unique only
  among Open flags, and only when every part of the key is present.

## Relationships and ownership

- **When a relationship gets its own set:** when a member can have any number
  of them, when something refers to it, when it has stages or an order of its
  own, or when the same pair can occur twice (a flag filed again after a
  dismissal). Otherwise its data goes on the parameter's set or inside the
  owner's row (the proposal, section 6).
- **The declaring side owns:** whatever a member's declaration contains (its
  fields, stage fields, and set fields) goes away with it.
- **References block deletion:** a reference held anywhere else must still
  point to a member, so deleting a member that something refers to fails at
  commit until the reference is dealt with.
- **No automatic cleanup:** it would be behavior nobody wrote down, so an
  action removes what depends on a member, or refuses. The commit checks are
  always on, in production too, and cost what the request writes, not how
  much data exists.

## Time

- **An action reads the current time from the engine:** the time of the
  request, the same for every action in it, and never earlier than any
  committed time. There is no second, "real" clock inside a request.
- **A `Time` input** only when someone chooses it (a due date, when a timer
  should fire) or to carry an earlier moment into a later request.

## Identities

- **What creates them:** only an owned top-level set or seq. A subset's
  members keep their identities, a parameter's come from outside, and
  singletons and set-field entries have none; if something must refer to an
  entry, make it a set.
- **Promises:** stable across stage changes, distinct across sets and concept
  instances, never reused (even after a restore or a migration), never chosen
  by callers, never a credential.
- **Set or value?** If something must be referable from elsewhere, or must
  never be reused, declare a set. If it only needs to be fresh, it's a value
  (a `Nonce`).
- **External identifiers are values** scoped to their issuer (`unique provider
  and providerCustomerId`). An import gets a fresh identity plus `an optional
  unique LegacyId`.
- **On the wire:** `Concept.Set~N`. A set's origin can have aliases, so a
  renamed or merged set keeps old links working.

## Singletons

- **Starting values.** A required singleton comes from the generated `Initial`
  struct given to `App::start`; it's the current value until an action
  replaces it, and it can't be cleared (only optional singletons have
  `clear`). A singleton whose fields are all optional or collections starts
  empty.
- **A required singleton subset** (`a Root Task`) isn't in `Initial`: a `when
  started` reaction must set it, or the start faults (`UnsetAtStartup`).
  Deleting its member without a successor fails at commit.
- **A singleton subset can have fields** (`an optional Featured Item with a
  featuredAt Time`).
- **Restrictions:** a singleton isn't a field type (`SingletonFieldType`) or a
  signature part type (`SingletonPartType`), takes no singular, and can't
  share a name with a set, member type, or parameter. `unique` is an error on
  its own fields but allowed inside its set fields' blocks.

## Sequences

- A top-level seq holds each member once; a field seq may repeat.
- Lookups on a seq, by a field or by a stage, answer in the seq's order.
- The engine keeps order as spaced tags in memory and journals each change by
  identity (appended, moved before a member, removed), so a move writes only
  the moved member and arrival order is exactly commit order.

## Collections and set-field blocks

- **Never `optional`:** empty means unset (`OptionalCollection`); a collection
  is a plain list in Rust and `[]` on the wire. If empty and unanswered
  differ, name the difference with a subset.
- **No collection of collections.** Use a set with its own set field, a set
  field with fields, or a value type with a nested Rust form.
- **Fields belong to whatever their `with` is attached to:** `an Amount` at
  the top level is per member; one level down, it's per pair. A pair field
  that shadows an element field gets a warning
  (`PairFieldShadowsElementField`).
- **A set field's block** holds fields (required unless `optional`), `unique`
  lines, and `Rule:` lines. Only set fields take `with`; seq fields don't
  (`SeqFieldBlock`).
