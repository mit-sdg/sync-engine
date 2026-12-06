# Collection fields

A collection field holds several values or members for each owner:

```text
a set of Posts with
  a set of Tags                      ← each post has a set of tags
a set of Quizzes with
  a questions seq of Question        ← each quiz has an ordered list
```

Underneath, a collection field is **one relation of pairs**: (post, tag),
(post, tag), and so on. A post with no tags has no pairs. Both rules follow
from that, and both are kept from today's SSF.

## A collection field is never `optional`

"No tags" and "tags not set" are the same thing in the pairs reading: zero
pairs. Making a collection `optional` would need a hidden flag per owner, and
everyone reading the state would handle two kinds of nothing.

When empty and unset really differ, name the difference:

```text
a set of Profiles with
  a set of Allergies
a set of Answered Profiles           ← profiles that answered the allergy question
```

| Profile | Allergies | In Answered Profiles? | Meaning |
| --- | --- | --- | --- |
| Ari | (none) | no | has not answered |
| Bo | (none) | yes | answered: no allergies |
| Cy | nuts, dairy | yes | answered: two allergies |

A field such as `an optional allergiesAnsweredAt Time` works too, when the
time matters. Naming it is better than a hidden null, because "unset" can mean
several things (not asked, skipped, unknown, pending).

Benefits: no null-versus-empty bugs; a collection is a plain list in generated
Rust and `[]` on the wire, never `null`; storage and queries are just pairs.
Cost: none.

## A collection never holds another collection

`a tags set of set of String` is rejected. Inner sets would have no identity,
so "add Bo to the second group of this project" would be ambiguous, and
nothing could refer to an inner set or constrain it.

When data really is nested:

| The need | Write it as | Example |
| --- | --- | --- |
| inner groups that actions change or refer to | a set | `a set of Groups with a set of Members`, and `a set of Projects with a set of Groups` |
| several facts about each element | a set field with its own fields ([Fields on a set field](10-set-field-fields.md)) | `a set of Recipes with a set of Ingredients with an Amount` |
| nested data the concept never looks inside | a value type with a nested Rust representation | `a set of Shapes with a Polygon` |

Benefit: every collection field stays a flat relation of pairs, which the
engine's storage, indexes, commit-time promises, planner, and query language
all rely on. Allowing nested collections would mean storing documents, or
inventing hidden identities for inner sets. Cost: none for authors.

The open question of how deep `with` blocks may nest is where this rule meets
real structure: a set field inside a set field's block gives nested
collections whose elements are identified by their path of owners.
