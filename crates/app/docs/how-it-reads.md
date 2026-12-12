# How the app reader checks bindings

To check a binding, the app reader uses the instance name to find
a schema. It then looks for the member type in a set or sequence
the instance owns.

## How does the reader find the instances?

The [Blog example](../README.md#blog) uses four instances of three
concepts. The numbers at the left mark source lines. Each variant in
italics starts from this file.

```text
1 | app Blog
2 |
3 | concepts
4 |   Accounting
5 |   Posting [Author = Accounting.User]
6 |   Flagging [Reporter = Accounting.User, Target = Posting.Post or Announcements.Post]
7 |   Posting as Announcements [Author = Accounting.User]
```

Write the `app` header and the `concepts` heading at the left margin.
Indent each instance one level with a tab or a consistent number of
spaces. The reader skips blank lines and ignores text from `--` to the
end of the line.

The first name on an instance line selects a concept by key in the
[map of schemas](../README.md#what-the-reader-returns). By default, the
instance takes the concept name. Use `as` to give it another name.
Lines 5 and 7 both use the `Posting` schema. Only line 5 declares an
instance named `Posting`.

The reader collects instance names before checking bindings. In a
binding, the name before the dot can refer to any instance. That lets
`Flagging` on line 6 refer to `Announcements` on line 7.

Each instance name must be unique. The reader reports a duplicate
at the second declaration. To identify the error in Rust, match on
`diagnostic.kind`. Its type is the [`app::Kind` enum](../src/messages.rs).
Each variant has a stable name, in this case `app::Kind::DuplicateInstance`.

## Which name is missing?

A missing schema and a missing instance produce different errors
even when both involve the same name.

In *Missing schema*, the map lacks the key `Accounting`. The reader
reports `UnknownConcept` on line 4. It knows the instance name, so
it skips checking `Accounting.User` on lines 5, 6 and 7. Add the
Accounting schema under its concept name.

```text
4:3: error: There is no concept named `Accounting`.
  Use the name in a checked concept's header.
```

In *Renamed accounts*, the map contains all three schemas. Replace
line 4 with this declaration.

```text
  Accounting as Readers
```

Only `Readers` names this instance, so each use of `Accounting.User`
produces `UnknownInstance`.

```text
5:21: error: There is no instance named `Accounting` in this application.
  Use a name from the `concepts` section, using its `as` name if it has one.
6:24: error: There is no instance named `Accounting` in this application.
  Use a name from the `concepts` section, using its `as` name if it has one.
7:38: error: There is no instance named `Accounting` in this application.
  Use a name from the `concepts` section, using its `as` name if it has one.
```

Change all three uses to `Readers.User`.

The [concept reader](../../concept/README.md) normalizes names to Unicode
normalization form C (NFC). The app reader compares the text as written.
If the map key contains `É` and the app file uses `E` followed by a
combining acute accent, the reader reports `UnknownConcept`.

## Which parameters can a binding fill?

Use the parameters from the concept header. Fill each once, separating
bindings with commas. The reader skips the types in a binding if the
parameter is unknown or repeats an earlier parameter.

[Posting](../../../fixtures/concepts/examples/Posting.concept) declares
only `Author`. These variants add a second binding to line 5. Both
errors point to the start of the second parameter at 5:38.

| Variant | Extra binding | `app::Kind` | Message |
| --- | --- | --- | --- |
| *Extra editor* | `Editor = Accounting.User` | `UnknownParameter` | `Posting` has no parameter named `Editor`. |
| *Repeated author* | `Author = Accounting.User` | `DuplicateParameter` | The parameter `Author` is filled more than once. |

## Which types can fill a parameter?

For `Target = Posting.Post or Announcements.Post`, each alternative
names an instance and a member type. The reader looks for that member
type in a set or sequence (`seq`) the instance owns. The concept must
declare the set or sequence directly under `state`.

In *Ordered posts*, change `a set of Posts with` in Posting to
`a seq of Posts with`. A sequence keeps its members in order. Posting
still owns `Posts`, so `Posting.Post` still fills `Target`.

An instance can supply its own member type. In *Flags on flags*, this
replacement for line 6 lets a flag refer to another flag. The reader
accepts `Flagging.Flag` because Flagging owns `Flags`.

```text
  Flagging [Reporter = Accounting.User, Target = Flagging.Flag]
```

Posting stores the body of each post in a field. Its type, `Body`, is
a *value type*. The concept implementation supplies its Rust
representation. These alternatives for the first type in `Target` on
line 6 show why a binding needs an owned member type.

| Type | Result |
| --- | --- |
| `Posting.Post` | Posting owns the set `Posts`. Its member type is `Post`. |
| `Posting.Posts` | `NotOwnedType` because `Posts` names the set. |
| `Posting.Author` | `NotOwnedType` because Posting gets its authors through a parameter. |
| `Posting.Body` | `NotOwnedType` because `Body` describes a value and identifies no set member. |

Join alternatives with `or`. Each pair of instance name and member type
can occur only once per binding. In *Repeated target*, this replacement
for line 6 lists the same post type twice.

```text
  Flagging [Reporter = Accounting.User, Target = Posting.Post or Posting.Post]
```

The reader reports `DuplicateType` at the second `Posting.Post`.

```text
6:66: error: `Posting.Post` is listed more than once for this parameter.
  List each type only once.
```

## Where does the reader keep the names?

On success, `app::read` returns the checked `App` in `reading.app`.
The reader keeps instances, bindings and member types in source order.
This outline follows the second alternative of `Target` through the
[Rust fields](../src/schema.rs). Indices start at 0.

```text
App
  instances[2]                 Instance
    name                       Flagging
    bindings[1]                Binding
      parameter                Target
      types[1]                 OwnedType
        instance               Announcements
        member                 Post
        set                    Posts
```

A `Name` holds the spelling in `text` and the position in `at`. Lines
and columns start at 1. Columns count Unicode scalar values, including
indentation. These fields distinguish a use of `Announcements` on line 6
from its declaration on line 7.

| Field | Text | Line and column |
| --- | --- | --- |
| `OwnedType.instance` | `Announcements` | 6:66 |
| `OwnedType.member` | `Post` | 6:80 |
| `Instance.concept` | `Posting` | 7:3 |
| `Instance.name` | `Announcements` | 7:14 |

In the picture, blue lines connect each name to the field that keeps it.
Follow the gray arrows from `Announcements` to its declaration and then
to the Posting schema. There `Posts` names the set and `Post` names its
member type. The reader takes `OwnedType.set` from the schema, so this
string has no position in the app file.

![Announcements at 6:66 and Post at 6:80 fill the instance and member fields of an OwnedType. Posting at 7:3 and Announcements at 7:14 fill the concept and name fields of an Instance. The instance field refers to the Instance's name, the concept field refers to the Posting schema, and the set field refers to its set Posts, without a position.](images/names-and-positions.svg)

## Which errors appear together?

The reader reports independent errors in source order, even on the
same line. In *Missing bindings*, this line replaces line 6.

```text
  Flagging
```

Each missing parameter produces a `MissingParameter` diagnostic at
the instance name. Both errors point to 6:3. The reader lists
`Reporter` before `Target` because that is their order in the
[concept header](../../../fixtures/concepts/examples/Flagging.concept).
The hint uses `Author` as an example of the syntax. To fix line 6,
restore the bindings for `Reporter` and `Target`.

```text
6:3: error: The instance `Flagging` does not fill its `Reporter` parameter.
  Fill it in brackets, as in `[Author = Accounting.User]`.
6:3: error: The instance `Flagging` does not fill its `Target` parameter.
  Fill it in brackets, as in `[Author = Accounting.User]`.
```

In *Unqualified author*, this line replaces line 7.

```text
  Posting as Announcements [Author = User]
```

The reader reports `MalformedInstance` because `User` lacks an instance
name. The incomplete declaration still names `Announcements`. On line 6
the reader checks `Reporter` and `Posting.Post` but skips the alternative
`Announcements.Post` to avoid a second error for the same mistake.

```text
7:38: error: This line is not a concept instance.
  Write a concept name, optionally `as Instance`, then any bindings in brackets, as in `Posting as News [Author = Accounting.User]`.
```

## Changing the reader

If you contribute to `app`, start with [`app::read`](../src/lib.rs).
The layout reader groups lines and checks indentation. It calls the
parser to match each line against the grammar. The checker then
resolves names and checks ownership against the schemas.

The parser records what it can read from an instance line in a private
`written::Instance`. The checker uses its `bindings` field to distinguish
a malformed declaration from one with no bindings.

- In *Unqualified author*, the parser recovers the name but sets
  `bindings` to `None`. The checker keeps the name and skips the bindings.
- In *Missing bindings*, the parser returns `Some` with an empty list.
  The checker compares the list with the parameters in the schema.

Use this map to find the code that owns each rule.

| To change | Start here |
| --- | --- |
| Sections, comments or indentation | [Layout](../src/layout.rs) and [shared line handling](../../source/src/layout.rs) |
| Syntax and recovery of instance names | [Grammar](../src/app.pest), [parser](../src/grammar.rs) and [written types](../src/written.rs) |
| Name resolution or ownership checks | [Checker](../src/check.rs) and [checked types](../src/schema.rs) |
| Diagnostic kinds, messages or hints | [Messages](../src/messages.rs) |
| Public result or diagnostic order | [Reader](../src/lib.rs) |
