# How the app reader checks bindings

To check a binding, the app reader uses the instance name to find
a schema. It then looks for the member type in a set or sequence
the instance owns.

## How does the reader find the instances?

The [seven-line Blog example](../README.md#blog) uses four instances of
three concepts. The numbers at the left mark source lines. Each variant
in italics starts with this file and the
[three schemas](../README.md#checking-blog) from the README.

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

Every name in an `.app` file starts with an uppercase Unicode letter.
The remaining characters can be letters, marks, decimal digits or
underscores. In `Accounting as readers`, the lowercase `r` makes the
line malformed.

The reader collects instance names before checking bindings. In a
binding, the name before the dot can refer to any instance. That lets
`Flagging` on line 6 refer to `Announcements` on line 7.

Each instance name must be unique. The reader reports a duplicate
at the second declaration. To identify the error in Rust, match on
`diagnostic.kind`. Its type is the [`app::Kind` enum](../src/messages.rs).
Each variant has a stable name, in this case `app::Kind::DuplicateInstance`.

## Which name is missing?

Both `Author` bindings and the `Reporter` binding use `Accounting.User`.
The reader looks up `Accounting` once as a concept on line 4 and three
times as an instance on lines 5, 6 and 7.

In *Missing schema*, omit the `Accounting` key from the schema map.
All three uses still name the instance on line 4. The reader reports
one `UnknownConcept` there and skips all three checks of `User` because
it has no schema for that instance.

In *Renamed accounts*, keep all three schemas and add `as Readers` after
`Accounting` on line 4. The reader finds the `Accounting` schema for
`Readers`. No instance named `Accounting` remains, so the reader reports
`UnknownInstance` at each use.

To fix *Missing schema*, put the schema back under the key `Accounting`.
The error points to the declaration.

```text
4:3: error: There is no concept named `Accounting`.
  Use the name in a checked concept's header.
```

To fix *Renamed accounts*, change `Accounting.User` to `Readers.User` at
each of the three positions below.

```text
5:21: error: There is no instance named `Accounting` in this application.
  Use a name from the `concepts` section, using its `as` name if it has one.
6:24: error: There is no instance named `Accounting` in this application.
  Use a name from the `concepts` section, using its `as` name if it has one.
7:38: error: There is no instance named `Accounting` in this application.
  Use a name from the `concepts` section, using its `as` name if it has one.
```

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

For *Ordered posts*, leave `Blog.app` unchanged. Copy
[`fixtures/concepts/examples/Posting.concept`](../../../fixtures/concepts/examples/Posting.concept)
into `crates/app/examples`. In the copy, change `a set of Posts with` to
`a seq of Posts with`. A sequence keeps its members in order.
In [`read_blog.rs`](../README.md#checking-blog), use
`include_str!("Posting.concept")` for Posting.

The program calls `concept::read` on the copy to rebuild the schema
that `Posting` and `Announcements` share. Each instance now owns a
sequence called `Posts` with member type `Post`. The app reader stores
`Posts` in both `OwnedType.set` fields. The program prints the same
`Target` alternatives because it labels both sets and sequences `set`.

```text
Flagging.Target
  Posting.Post (set Posts)
  Announcements.Post (set Posts)
```

An instance can supply its own member type. In *Flags on flags*, this
replacement for line 6 lets a flag refer to another flag. The reader
accepts `Flagging.Flag` because Flagging owns `Flags`.

```text
  Flagging [Reporter = Accounting.User, Target = Flagging.Flag]
```

Posting stores the body of each post in a field. Its type, `Body`, is
a value type. The concept implementation supplies its Rust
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

Return to the [seven-line Blog example](../README.md#blog). The checked
`App` in `reading.app` keeps instances, bindings and member types in
source order. Indices start at 0. The outline follows the
[Rust fields](../src/schema.rs) from `Flagging` to the second alternative
of its `Target` binding.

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

`instances[2]` (`Flagging`) contains the binding. Its second alternative,
`types[1]`, names `instances[3]` (`Announcements`) as the source of `Post`.

A `Name` holds the spelling in `text` and the position in `at`. Lines
and columns start at 1. Columns count Unicode scalar values, including
indentation.

In the picture, blue lines connect each name to the field that keeps it.
The gray arrows number the checker's lookups. Lookup 1 matches
`Announcements` from line 6 to the name of `instances[3]` on line 7.
Lookup 2 follows that instance's concept, `Posting`, to its schema.
Lookup 3 matches `Post` to the member type in that schema. The dashed
arrow copies the set name `Posts` into `OwnedType.set`. This string has
no position in the app file.

![Lines 6 and 7 of Blog above two records. In instances[2].bindings[1].types[1], an OwnedType, instance holds Announcements at 6:66 and member holds Post at 6:80. In instances[3], an Instance, concept holds Posting at 7:3 and name holds Announcements at 7:14. Lookup 1 matches the OwnedType's instance to the Instance's name. Lookup 2 follows the Instance's concept to the Posting schema, which has the set Posts with member type Post. Lookup 3 matches the OwnedType's member to that member type. A dashed arrow copies Posts from the schema into OwnedType.set, which has no position.](images/names-and-positions.svg)

## Which errors appear together?

The reader reports independent errors in source order, even on the
same line. In *Two bad bindings*, replace line 6 with this line.

```text
  Flagging [Reporter = Accounting.Name, Target = Absent.Post]
```

The reader reports `NotOwnedType` at 6:35 because `Name` is a value
type. It still checks `Target` and reports `UnknownInstance` at 6:50
because Blog declares no instance named `Absent`.

```text
6:35: error: `Accounting.Name` does not name a member type that `Accounting` owns.
  Use the member type of a top-level set the instance owns, as in `Posting.Post`.
6:50: error: There is no instance named `Absent` in this application.
  Use a name from the `concepts` section, using its `as` name if it has one.
```

Two errors can also share a position. In *Missing bindings*, this line
replaces line 6.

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
