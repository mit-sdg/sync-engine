# Fields on a set field

## The problem

Some values depend on two things at once. A recipe uses an amount of each
ingredient, and the amount depends on *both* the recipe and the ingredient.
Today's SSF has no direct way to say this.

The team thread tried two versions.

**Reading it as a subset (Eagon's version):**

```text
concept Cooking [Ingredient]

a set of Recipes with
  a set of Recipe Ingredients

a set of Recipe Ingredients with
  an amount Number
```

Two capitalized words make `Recipe Ingredients` a subset of the ingredients,
and each member has *one* amount:

| Step | Action | State |
| --- | --- | --- |
| 1 | Bread uses 500 g flour | flour is a Recipe Ingredient, amount 500; Bread → {flour} |
| 2 | Cake uses 200 g flour | flour's amount becomes 200; Cake → {flour} |
| | | **Bread now says 200 g of flour** |

This is relational, and flour stays the real Ingredient. But the amount
belongs to flour itself, so Bread and Cake share it.

**An entry type (Barish's version):**

```text
a set of RecipeIngredients with
  a Recipe
  an Ingredient
  an Amount
  unique recipe and ingredient
```

| Step | Action | State |
| --- | --- | --- |
| 1 | Bread uses 500 g flour | e1 = (Bread, flour, 500) |
| 2 | Cake uses 200 g flour | e2 = (Cake, flour, 200) |

This works. The costs:

- it invents an identity (e1, e2) that nobody needed;
- it needs a `unique` line to say each ingredient appears once per recipe;
- deleting a recipe leaves its entries pointing at nothing, unless the delete
  action removes them first.

## The form

A set field may end in `with`, followed by fields indented one level further.
Those fields belong to the pair: (this recipe, this ingredient).

```text
a set of Recipes with
  a set of Ingredients with
    an Amount
    a Unit
    an optional Note
```

This reads as "each recipe has a set of ingredients, each with an amount, a
unit, and maybe a note."

| Step | Action | Bread | Cake |
| --- | --- | --- | --- |
| 1 | Bread uses 500 g flour | flour: 500, g | |
| 2 | Cake uses 2 cups flour, note "sifted" | flour: 500, g | flour: 2, cups, "sifted" |
| 3 | Bread adds 10 g salt | flour: 500, g; salt: 10, g | flour: 2, cups, "sifted" |
| 4 | delete Bread | (gone, with its ingredients) | unchanged |

With one value, it is simply:

```text
a set of Recipes with
  a set of Ingredients with
    an Amount
```

## One rule: fields belong to whatever their `with` is attached to

```text
a set of Ingredients with        ← top level: fields of each ingredient, shared everywhere
  a Calories

a set of Recipes with
  a set of Ingredients with      ← inside Recipes: fields of each (recipe, ingredient) pair
    an Amount
```

This places the subset version precisely. Its `with` was attached to the
ingredients themselves, so the amount was shared. The same words one level
down give the per-recipe amount, and the elements are still real Ingredients.

## What changes from today's SSF

Today only top-level declarations take `with`. A field line has no body, and
collections of collections are rejected (`a tags set of set of String`).

| | Today | Now |
| --- | --- | --- |
| A set field | `a set of Ingredients` | the same, and it may also end in `with` |
| A body under that field | not allowed | indented one level further: fields, `unique` lines, `Rule:` lines |
| What the inner fields describe | — | the pair (owner, element) |

What stays the same:

- Top-level declarations, subsets, and set fields *without* `with` mean exactly
  what they mean today.
- Elements of a set field must still be members of their set: flour must be
  an Ingredient.
- Deleting a recipe removes its set field, and now the inner fields go with
  it.
- Inner fields are required unless marked `optional`, like any field.
- Sets of sets stay disallowed. The elements are ordinary Ingredients; they
  just carry fields.

`unique` inside the block means unique **within one owner**. Under a recipe's
ingredients, `unique step` means no two ingredients of the *same* recipe share
a step. Two different recipes can.

## How it relates to an entry type

The form expands into today's SSF:

```text
a set of Recipes with
  a set of Ingredients with
    an Amount
```

expands to:

```text
a set of Recipes

a set of RecipeAmounts with        ← a name the expansion invents; nothing else can use it
  a Recipe
  an Ingredient
  an Amount
  unique recipe and ingredient
```

plus one rule: the entries belong to their recipe and are deleted with it.

| | Field with `with` | Entry type |
| --- | --- | --- |
| What identifies an amount | the (recipe, ingredient) pair | a generated identity |
| At most one amount per ingredient in a recipe | built in | a `unique` line |
| Deleting Bread | Bread's amounts go with it | breaks a promise unless removed first |
| Removing flour while Bread uses it | breaks a promise | breaks a promise |

An entry type is still the right model when **something else must refer to
one of the pairs**, such as a review of one specific line in a recipe. A pair
has no identity of its own, so it cannot be referred to.

Changing a field-with-`with` into an entry type later is a real migration
(updated 2026-12-10): the pairs live inside their owner's row, while an entry
type is a set of its own whose rows each get a new identity, and the first
version of declared migrations doesn't move rows into new identities
(`../engine/12-migrations.md`). Because the pairs are written with the owner's
whole row, a collection that keeps growing belongs in its own set from the
start (`introduction.md`, section 6).

## Why not a `per` keyword

The first idea was a new keyword:

```text
a set of Recipes with
  an Amount per Ingredient
```

It handles one value. With several values, two `per` fields are two
independent maps:

```text
a set of Recipes with
  an Amount per Ingredient
  a Unit per Ingredient
```

Nothing says their keys agree, so Bread could have a unit for salt but no
amount. A `with` on a set field keeps the values together, and it extends a
form SSF already has instead of adding a keyword.

## Engine side

- **Storage.** Rows of (recipe, ingredient, amount, unit, note), with each
  (recipe, ingredient) pair at most once. That is what the entry type stores,
  minus its identity column.
- **Promises.** Inner fields follow the same rules as any field. Deleting a
  recipe deletes its rows. Removing flour while some recipe still lists it
  breaks a promise, as with any reference.
- **Reading.** "Bread's ingredients with amounts" and "which recipes use
  flour" are both fast. The second uses the reverse index the engine builds for
  every reference.
- **In Rust,** something like the following; the names are illustrative:

  ```rust
  tx.recipe_ingredients(bread).set(flour, IngredientFields { amount: 500, unit: grams, note: None });
  tx.recipe_ingredients(bread).remove(flour);
  ```

## Scope for now

- **Set fields only.** A `seq` field with `with` is postponed. With repeats,
  Bread's list can be flour (500), salt, flour (50), and "change flour's
  amount" is ambiguous. Actions and queries would need a way to point at a
  *position*, which has not been designed. Until then, ordered lines with
  repeats use an entry type, such as `a seq of Lines`.
- **Depth is a later decision.** Every example so far needs one level. A fixed
  limit of one level was considered, but it could feel arbitrary, which works
  against keeping the language small and regular. Decide when a real concept
  needs more.
- **A warning** when the same field name appears both on the element's own
  declaration and inside a set field's block, since one indentation level is
  the whole difference in meaning.

## Risks

1. **Indentation decides meaning.** `an Amount` under `a set of Ingredients`
   at the top level is shared; one level deeper, it is per recipe. Both parse.
   This is mitigated by the warning above, and by editor hovers that state the
   meaning ("amount: one per (recipe, ingredient)").
2. **Pairs have no identity.** If a pair later needs to be referred to, it
   becomes an entry type, which means a data migration. That migration is
   mechanical.
3. **The side you declare on matters.** Declared under Recipes, deleting
   Bread removes its amounts, and removing flour breaks a promise. Declared
   under Ingredients (`a set of Recipes with an Amount`), it is the other way
   round. Plain set fields already behave like this.

   **Decided:** this is intended, and SSF's wording changes. The current
   reference says which side declares a relation "implies nothing about
   storage, navigation, or ownership". The new wording: the side does not
   change what can be read, or how fast (the engine indexes both directions),
   but it decides **ownership**. A field, a set field, and the pairs in a set
   field's block belong to the member whose declaration contains them, and go
   away when that member is deleted. A reference held anywhere else must still
   point to a member, so deleting the referenced member fails at commit until
   the reference is dealt with.
4. **A pull toward documents.** Deep nesting would turn SSF into a document
   schema, the embedding question from issue #9 gap 6. The engine stores rows
   either way and reads both directions equally fast, so nesting never buys
   performance.
5. **The query language** will need a way to read pair fields. That is for when
   compositions are designed.
