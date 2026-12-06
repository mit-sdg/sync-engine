# Names

## Plurals

A set is named by its type plus "s". That is the only plural form recognized.
For any other plural, write the singular explicitly.

| Declaration | Type of its members | Why |
| --- | --- | --- |
| `a set of Posts` | `Post` | plus "s" |
| `a set of Diarys` | `Diary` | plus "s"; not real English, and that is fine |
| `a set of Categories (Category)` | `Category` | not plus "s", so the singular is written |
| `a set of People (Person)` | `Person` | irregular, so the singular is written |
| `a set of Classes (Class)` | `Class` | "Class" plus "s" would be "Classs" |
| `a set of Libros` | `Libro` | Spanish; plus "s" happens to work |
| `a set of Kitablar (Kitab)` | `Kitab` | Azerbaijani; the singular is written |

- There is no dictionary of irregular English words and no other English rule.
  This replaces the vendored pluralizer and its special cases, such as
  "Syllabus" becoming "Syllabuses".
- The rule works for names in any language, because anything other than plus
  "s" is written out.
- Plural rules for other languages are postponed.

**Engine side:** this is naming only; nothing happens at runtime. The checker
resolves each singular to its set. When a singular matches no set, the error
names the declaration and suggests the explicit form:

```text
"Category" does not name a set. Did you mean:
  a set of Categories (Category)
```

## The language never changes the user's words

Keywords such as `a set of`, `with`, `is`, and `or` are fixed tokens, so they
work for specifications written in any language. The user's own identifiers
are never inflected. That is why:

- plurals are plus "s" or written explicitly, with no dictionary (above); and
- a proposal to name classifications with an apostrophe, `a Note's Status is
  …`, was rejected ([Classifications](05-classifications.md)).

## No aliases

`alias Alias for Target` is removed. Every type has exactly one name: a set's
singular, given by plus "s" or written explicitly.

- Its main job was fixing plurals the vendored pluralizer got wrong. The
  explicit singular now does that:

  ```text
  alias Syllabus for Syllabi            ← before
  a set of Syllabi (Syllabus)           ← now
  ```

- What remained was giving one thing two names inside a concept, which makes
  a specification harder to read.
- Commons' 55 specifications use no aliases.

**Engine side:** nothing at runtime. The checker loses one way of resolving
names, so it gets simpler.

## Letter case carries meaning

This was decided earlier by the team and is kept. A type begins with an
uppercase letter and a field name with a lowercase one:

| Written | Meaning |
| --- | --- |
| `unique Email` | a unique field named `email`, of type `Email` |
| `unique email` | a uniqueness constraint on an existing field `email` |
| `a Verified User` | a field named `verifiedUser`, holding a Verified User |
| `a verified User` | a field named `verified`, holding a User |

## Implicit field names

This was also decided earlier and is kept. A field may leave out its name, and
it is then named for its type:

```text
a set of Comments with
  an Author          ← field "author", type Author
  a Target           ← field "target", type Target
```

When the role matters, write a name: `a sponsor User`, `a candidate User`. Two
fields of the same type always need written names.
